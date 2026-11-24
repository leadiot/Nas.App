use crate::api;
use crate::error::{AppError, AppResult};
use crate::session::TerminalInfo;
use crate::sync::logger;
use crate::sync::paths;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

#[derive(Clone)]
pub struct Transfer {
    pub chunk_size: u64,
    pub semaphore: Arc<Semaphore>,
}

impl Transfer {
    pub fn new(chunk_size: u64, concurrency: usize) -> Self {
        Self {
            chunk_size: chunk_size.max(256 * 1024),
            semaphore: Arc::new(Semaphore::new(concurrency.clamp(1, 16))),
        }
    }
}

/// 计算文件的 SHA-256 十六进制摘要。
pub async fn sha256_file(path: &Path) -> AppResult<String> {
    let mut file = tokio::fs::File::open(path)
        .await
        .map_err(|e| AppError::Io(format!("{}: {e}", path.display())))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];

    loop {
        let read = file
            .read(&mut buffer)
            .await
            .map_err(|e| AppError::Io(e.to_string()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }

    Ok(hex::encode(hasher.finalize()))
}

/// 上传文件：大于分片阈值走分片与合并，否则整体上传。
pub async fn upload(
    http: &reqwest::Client,
    info: &TerminalInfo,
    name: &str,
    path: &Path,
    hash: &str,
    transfer: &Transfer,
) -> AppResult<()> {
    let metadata = tokio::fs::metadata(path)
        .await
        .map_err(|e| AppError::Io(format!("{}: {e}", path.display())))?;
    let size = metadata.len();

    if size <= transfer.chunk_size {
        return api::upload_small(http, info, name, path).await;
    }

    let total = size.div_ceil(transfer.chunk_size);
    logger::info(
        "传输",
        format!("分片上传开始：{name}（{size} 字节，{total} 片）"),
    );
    let existing = api::check_chunks(http, info, hash).await?;
    let mut set = JoinSet::new();

    for index in 0..total {
        let chunk_name = format!("{index}.chunk");
        if existing.iter().any(|item| item == &chunk_name) {
            continue;
        }

        let permit = transfer
            .semaphore
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| AppError::Api("上传并发已关闭".to_string()))?;
        let http = http.clone();
        let info = info.clone();
        let path = path.to_path_buf();
        let hash = hash.to_string();
        let chunk_size = transfer.chunk_size;

        set.spawn(async move {
            let _permit = permit;
            let offset = index * chunk_size;
            let length = chunk_size.min(size - offset);
            let bytes = read_segment(&path, offset, length).await?;
            api::upload_chunk(&http, &info, &hash, index, bytes).await
        });
    }

    while let Some(result) = set.join_next().await {
        result
            .map_err(|e| AppError::Api(format!("分片上传任务失败: {e}")))??;
    }

    api::merge_chunks(http, info, hash).await?;
    logger::info("传输", format!("分片上传完成：{name}"));

    Ok(())
}

async fn read_segment(path: &Path, offset: u64, length: u64) -> AppResult<Vec<u8>> {
    let mut file = tokio::fs::File::open(path)
        .await
        .map_err(|e| AppError::Io(format!("{}: {e}", path.display())))?;
    file.seek(std::io::SeekFrom::Start(offset))
        .await
        .map_err(|e| AppError::Io(e.to_string()))?;
    let mut buffer = vec![0u8; length as usize];
    let mut read = 0usize;
    while read < buffer.len() {
        let count = file
            .read(&mut buffer[read..])
            .await
            .map_err(|e| AppError::Io(e.to_string()))?;
        if count == 0 {
            break;
        }
        read += count;
    }
    buffer.truncate(read);

    Ok(buffer)
}

/// 下载文件到目标路径，支持分片与断点续传。
/// `expect_hash` 是远端记录的 SHA-256：续传复用旧分片时用它兜住同名替换导致的拼接错误。
#[allow(clippy::too_many_arguments)]
pub async fn download(
    http: &reqwest::Client,
    info: &TerminalInfo,
    res_id: i64,
    size: i64,
    target: &Path,
    transfer: &Transfer,
    temp_root: &Path,
    expect_hash: Option<&str>,
) -> AppResult<()> {
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| AppError::Io(e.to_string()))?;
    }
    let size = size.max(0) as u64;
    tokio::fs::create_dir_all(temp_root)
        .await
        .map_err(|e| AppError::Io(e.to_string()))?;

    // 临时文件统一落在 .nas/tmp，拼接完成后再移动到目标路径。
    let temp = temp_root.join(format!("{res_id}.nas"));

    if size <= transfer.chunk_size {
        let bytes = api::download_file(http, info, res_id).await?;
        write_bytes(&temp, &bytes).await?;
        replace_file(&temp, target).await?;
        return Ok(());
    }

    let chunk_dir = temp_root.join(res_id.to_string());
    tokio::fs::create_dir_all(&chunk_dir)
        .await
        .map_err(|e| AppError::Io(e.to_string()))?;

    let total = size.div_ceil(transfer.chunk_size);
    logger::info(
        "传输",
        format!("分片下载开始：{res_id}（{size} 字节，{total} 片）"),
    );
    let mut set = JoinSet::new();
    let mut reused = 0u64;
    for index in 0..total {
        let chunk_path = chunk_dir.join(format!("{index}.chunk"));
        let offset = index * transfer.chunk_size;
        let length = transfer.chunk_size.min(size - offset);
        if let Ok(meta) = tokio::fs::metadata(&chunk_path).await {
            if meta.len() == length {
                reused += 1;
                continue;
            }
        }

        let permit = transfer
            .semaphore
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| AppError::Api("下载并发已关闭".to_string()))?;
        let http = http.clone();
        let info = info.clone();
        set.spawn(async move {
            let _permit = permit;
            let bytes =
                api::download_range(&http, &info, res_id, offset, offset + length - 1).await?;
            write_bytes(&chunk_path, &bytes).await
        });
    }

    while let Some(result) = set.join_next().await {
        result
            .map_err(|e| AppError::Api(format!("分片下载任务失败: {e}")))??;
    }

    let mut output = tokio::fs::File::create(&temp)
        .await
        .map_err(|e| AppError::Io(e.to_string()))?;
    for index in 0..total {
        let chunk_path = chunk_dir.join(format!("{index}.chunk"));
        let mut input = tokio::fs::File::open(&chunk_path)
            .await
            .map_err(|e| AppError::Io(format!("{}: {e}", chunk_path.display())))?;
        tokio::io::copy(&mut input, &mut output)
            .await
            .map_err(|e| AppError::Io(e.to_string()))?;
    }
    output.flush().await.map_err(|e| AppError::Io(e.to_string()))?;
    drop(output);

    // 续传的分片只按长度复用，远端同名替换会拼出损坏文件：
    // 只要复用过本地分片就校验整体摘要，不匹配则清掉分片目录后报错，
    // 下一轮重试全是新下载的分片，既能拿到正确内容又不会反复失败。
    if reused > 0
        && let Some(expect) = expect_hash.filter(|hash| hash.len() == 64)
    {
        let actual = sha256_file(&temp).await?;
        if !actual.eq_ignore_ascii_case(expect) {
            tokio::fs::remove_dir_all(&chunk_dir).await.ok();
            tokio::fs::remove_file(&temp).await.ok();
            return Err(AppError::Api(format!(
                "分片下载摘要校验失败：{res_id}（期望 {expect}，实际 {actual}）"
            )));
        }
    }

    replace_file(&temp, target).await?;
    tokio::fs::remove_dir_all(&chunk_dir).await.ok();
    logger::info("传输", format!("分片下载完成：{res_id}"));

    Ok(())
}

async fn write_bytes(path: &Path, bytes: &[u8]) -> AppResult<()> {
    let mut file = tokio::fs::File::create(path)
        .await
        .map_err(|e| AppError::Io(format!("{}: {e}", path.display())))?;
    file.write_all(bytes)
        .await
        .map_err(|e| AppError::Io(e.to_string()))?;
    file.flush().await.map_err(|e| AppError::Io(e.to_string()))?;

    Ok(())
}

/// 用临时文件替换目标文件。
/// Windows 的 rename 自带替换语义，直接改名即可；先删后改会在两步之间被中断时丢掉旧文件。
async fn replace_file(temp: &Path, target: &Path) -> AppResult<()> {
    tokio::fs::rename(temp, target)
        .await
        .map_err(|e| AppError::Io(format!("{}: {e}", target.display())))?;

    Ok(())
}

/// 恢复文件修改时间（毫秒）。
pub fn restore_modified(path: &Path, modify_time: i64) -> AppResult<()> {
    let millis = crate::sync::model::normalize_time(modify_time);
    if millis <= 0 {
        return Ok(());
    }
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(|e| AppError::Io(e.to_string()))?;
    let time = std::time::UNIX_EPOCH
        .checked_add(std::time::Duration::from_millis(millis as u64))
        .ok_or_else(|| AppError::Io(format!("文件修改时间无效: {modify_time}")))?;
    file.set_modified(time)
        .map_err(|e| AppError::Io(e.to_string()))?;

    Ok(())
}

/// 在本地复制同摘要文件。
pub async fn copy_local(source: &Path, target: &Path) -> AppResult<()> {
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| AppError::Io(e.to_string()))?;
    }
    tokio::fs::copy(source, target)
        .await
        .map_err(|e| AppError::Io(e.to_string()))?;

    Ok(())
}

/// 临时目录。
pub fn temp_root(root: &Path) -> PathBuf {
    paths::temp_dir(root)
}
