use crate::api;
use crate::error::{AppError, AppResult};
use crate::session::TerminalInfo;
use crate::sync::logger;
use crate::sync::paths;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

#[derive(Clone)]
pub struct Transfer {
    chunk_size: Arc<AtomicU64>,
    pub semaphore: Arc<Semaphore>,
}

impl Transfer {
    pub fn new(chunk_size: u64, concurrency: usize) -> Self {
        Self {
            chunk_size: Arc::new(AtomicU64::new(chunk_size.max(256 * 1024))),
            semaphore: Arc::new(Semaphore::new(concurrency.clamp(1, 16))),
        }
    }

    pub fn chunk_size(&self) -> u64 {
        self.chunk_size.load(Ordering::Relaxed)
    }

    /// 设置页修改同步参数后立即生效，无需重启引擎。
    pub fn update_limits(&self, chunk_size: u64, concurrency: usize) {
        self.chunk_size
            .store(chunk_size.max(256 * 1024), Ordering::Relaxed);

        let target = concurrency.clamp(1, 16);
        let available = self.semaphore.available_permits();
        if target > available {
            self.semaphore.add_permits(target - available);
        } else if available > target {
            self.semaphore.forget_permits(available - target);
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

/// 按远端记录的 SHA-256 校验已下载内容。
///
/// 只有 64 位十六进制摘要才校验（旧服务端可能给 MD5 或空值，保持兼容）；
/// 不通过时由调用方清理临时文件与分片目录，下一轮重试会重新下载。
async fn ensure_hash(temp: &Path, expect_hash: Option<&str>, res_id: i64) -> AppResult<()> {
    let Some(expect) = expect_hash.filter(|hash| hash.len() == 64) else {
        return Ok(());
    };
    let actual = sha256_file(temp).await?;
    if actual.eq_ignore_ascii_case(expect) {
        Ok(())
    } else {
        Err(AppError::Api(format!(
            "下载摘要校验失败：{res_id}（期望 {expect}，实际 {actual}）"
        )))
    }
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

    if size <= transfer.chunk_size() {
        return api::upload_small(http, info, name, path).await;
    }

    let total = size.div_ceil(transfer.chunk_size());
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
        let chunk_size = transfer.chunk_size();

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
/// `expect_hash` 是远端记录的 SHA-256：小文件与分片拼接结果都会按它校验，
/// 兜住短响应、截断以及续传复用旧分片时的同名替换。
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

    if size <= transfer.chunk_size() {
        let bytes = api::download_file(http, info, res_id).await?;
        write_bytes(&temp, &bytes).await?;
        // 小文件同样校验摘要：短响应、截断或服务端返回错误页都会在此被拦下。
        if let Err(error) = ensure_hash(&temp, expect_hash, res_id).await {
            tokio::fs::remove_file(&temp).await.ok();
            return Err(error);
        }
        replace_file(&temp, target).await?;
        return Ok(());
    }

    let chunk_dir = temp_root.join(res_id.to_string());
    tokio::fs::create_dir_all(&chunk_dir)
        .await
        .map_err(|e| AppError::Io(e.to_string()))?;

    let total = size.div_ceil(transfer.chunk_size());
    logger::info(
        "传输",
        format!("分片下载开始：{res_id}（{size} 字节，{total} 片）"),
    );
    let mut set = JoinSet::new();
    let mut reused = 0u64;
    for index in 0..total {
        let chunk_path = chunk_dir.join(format!("{index}.chunk"));
        let offset = index * transfer.chunk_size();
        let length = transfer.chunk_size().min(size - offset);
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

    // 拼接结果一律按远端摘要校验：续传的旧分片可能被同名替换，
    // 新下载的分片也可能因短响应而截断。不匹配就清掉分片目录与临时文件，
    // 下一轮重试会拿到全新内容，不会反复失败也不会安装损坏文件。
    if let Err(error) = ensure_hash(&temp, expect_hash, res_id).await {
        tokio::fs::remove_dir_all(&chunk_dir).await.ok();
        tokio::fs::remove_file(&temp).await.ok();
        return Err(error);
    }

    replace_file(&temp, target).await?;
    tokio::fs::remove_dir_all(&chunk_dir).await.ok();
    logger::info(
        "传输",
        format!("分片下载完成：{res_id}（复用 {reused} 片）"),
    );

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

#[cfg(test)]
mod tests {
    use super::{ensure_hash, read_segment, sha256_file, Transfer};

    #[tokio::test]
    async fn rejects_content_that_does_not_match_expected_hash() {
        let dir = std::env::temp_dir().join(format!("nas-transfer-hash-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("创建临时目录失败");
        let file = dir.join("payload.bin");
        std::fs::write(&file, b"0123456789").expect("写临时文件失败");
        let actual = sha256_file(&file).await.expect("计算摘要失败");

        assert!(ensure_hash(&file, Some(&actual), 1).await.is_ok());
        assert!(
            ensure_hash(&file, Some(&actual.to_uppercase()), 1)
                .await
                .is_ok(),
            "摘要大小写不敏感"
        );
        let error = ensure_hash(&file, Some(&"0".repeat(64)), 1)
            .await
            .expect_err("不匹配的摘要应被拒绝");
        assert!(error.to_string().contains("下载摘要校验失败"));
        // 非 64 位摘要（旧服务端 MD5 / 空值）保持兼容，不做校验
        assert!(
            ensure_hash(&file, Some("0123456789abcdef0123456789abcdef"), 1)
                .await
                .is_ok()
        );
        assert!(ensure_hash(&file, None, 1).await.is_ok());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn reads_requested_segment_and_updates_limits() {
        let file = std::env::temp_dir().join("nas_transfer_segment_test.bin");
        std::fs::write(&file, b"0123456789").expect("写临时文件失败");
        let segment = read_segment(&file, 3, 4).await.expect("读取分片失败");
        assert_eq!(segment, b"3456");
        std::fs::remove_file(&file).expect("清理临时文件失败");

        let transfer = Transfer::new(1024, 2);
        assert_eq!(transfer.chunk_size(), 256 * 1024);
        transfer.update_limits(2 * 1024 * 1024, 5);
        assert_eq!(transfer.chunk_size(), 2 * 1024 * 1024);
        assert_eq!(transfer.semaphore.available_permits(), 5);
    }
}
