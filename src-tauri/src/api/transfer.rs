use super::{
    build_authorization, file_url, get_json_value, get_json_value_opt, log_request, response_ok,
    status_error, AppError, AppResult, TOKEN_NAME,
};
use crate::session::TerminalInfo;

/// 远端文件信息，返回文件大小。
pub async fn file_size(
    http: &reqwest::Client,
    info: &TerminalInfo,
    res_id: i64,
) -> AppResult<i64> {
    let url = file_url(info, &format!("/NasFile/Info/{res_id}"));
    let value: serde_json::Value = get_json_value(http, &url, info).await?;

    let size = value
        .get("size")
        .or_else(|| value.get("Size"))
        .cloned()
        .unwrap_or(serde_json::Value::Number(0.into()));

    Ok(match size {
        serde_json::Value::Number(number) => number.as_i64().unwrap_or(0),
        serde_json::Value::String(text) => text.parse().unwrap_or(0),
        _ => 0,
    })
}

/// 整文件下载。
pub async fn download_file(
    http: &reqwest::Client,
    info: &TerminalInfo,
    res_id: i64,
) -> AppResult<bytes::Bytes> {
    let url = file_url(info, &format!("/NasFile/Df/{res_id}"));
    log_request("GET", &url, Some(info), "");
    let response = http
        .get(url)
        .header(TOKEN_NAME, build_authorization(info))
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    let status = response.status();
    if !status.is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(status_error(status, &text));
    }

    response
        .bytes()
        .await
        .map_err(|e| AppError::Http(e.to_string()))
}

/// 指定字节范围下载，用于分片续传。
pub async fn download_range(
    http: &reqwest::Client,
    info: &TerminalInfo,
    res_id: i64,
    start: u64,
    end: u64,
) -> AppResult<bytes::Bytes> {
    let url = file_url(info, &format!("/NasFile/Df/{res_id}"));
    log_request("GET", &url, Some(info), &format!("Range: bytes={start}-{end}"));
    let response = http
        .get(url)
        .header(TOKEN_NAME, build_authorization(info))
        .header(reqwest::header::RANGE, format!("bytes={start}-{end}"))
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    let status = response.status();
    if !status.is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(status_error(status, &text));
    }

    let expected = (end - start + 1) as usize;
    let bytes = response
        .bytes()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    // 206 也可能只返回部分内容；长度不符必须报错，否则写入的分片是截断数据，
    // 拼接后覆盖目标文件且分片会被清掉，失去重试机会。
    if bytes.len() != expected {
        return Err(AppError::Http(format!(
            "分片响应长度不符：期望 {expected} 字节，实际 {} 字节（状态 {status}）",
            bytes.len()
        )));
    }

    Ok(bytes)
}

/// 小文件整体上传。
pub async fn upload_small(
    http: &reqwest::Client,
    info: &TerminalInfo,
    name: &str,
    path: &std::path::Path,
) -> AppResult<()> {
    let metadata = tokio::fs::metadata(path)
        .await
        .map_err(|e| AppError::Io(format!("{}: {e}", path.display())))?;

    let part = reqwest::multipart::Part::file(path)
        .await
        .map_err(|e| AppError::Io(e.to_string()))?
        .file_name(name.to_string());
    let form = reqwest::multipart::Form::new()
        .text("type", "ByFile")
        .text("file_name", name.to_string())
        .text("file_size", metadata.len().to_string())
        .part("file", part);

    let url = file_url(info, "/NasFile/File");
    log_request(
        "POST",
        &url,
        Some(info),
        &format!("type=ByFile&file_name={name}&file_size={}", metadata.len()),
    );
    let response = http
        .post(url)
        .header(TOKEN_NAME, build_authorization(info))
        .multipart(form)
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    response_ok(response).await
}

/// 查询已上传的分片名称。
pub async fn check_chunks(
    http: &reqwest::Client,
    info: &TerminalInfo,
    hash: &str,
) -> AppResult<Vec<String>> {
    let url = file_url(info, &format!("/NasFile/Check/{hash}"));
    let value: serde_json::Value = get_json_value_opt(http, &url, info).await?;

    let items = value
        .get("results")
        .or_else(|| value.get("items"))
        .or_else(|| value.get("Items"))
        .and_then(|item| item.as_array())
        .cloned()
        .unwrap_or_default();

    Ok(items
        .into_iter()
        .filter_map(|item| match item {
            serde_json::Value::String(text) => Some(text),
            serde_json::Value::Object(object) => object
                .get("name")
                .or_else(|| object.get("Name"))
                .and_then(|name| name.as_str())
                .map(|name| name.to_string()),
            _ => None,
        })
        .collect())
}

/// 上传单个分片。
pub async fn upload_chunk(
    http: &reqwest::Client,
    info: &TerminalInfo,
    hash: &str,
    index: u64,
    bytes: Vec<u8>,
) -> AppResult<()> {
    let size = bytes.len();
    let part = reqwest::multipart::Part::bytes(bytes).file_name(format!("{index}.chunk"));
    let form = reqwest::multipart::Form::new()
        .text("type", "ByPart")
        .text("hash", hash.to_string())
        .part("file", part);

    let url = file_url(info, "/NasFile/Chunk");
    log_request(
        "POST",
        &url,
        Some(info),
        &format!("type=ByPart&hash={hash}&index={index}&size={size}"),
    );
    let response = http
        .post(url)
        .header(TOKEN_NAME, build_authorization(info))
        .multipart(form)
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    response_ok(response).await
}

/// 合并已上传分片。
pub async fn merge_chunks(
    http: &reqwest::Client,
    info: &TerminalInfo,
    hash: &str,
) -> AppResult<()> {
    let url = file_url(info, &format!("/NasFile/Merge/{hash}"));
    log_request("POST", &url, Some(info), "");
    let response = http
        .post(url)
        .header(TOKEN_NAME, build_authorization(info))
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    response_ok(response).await
}
