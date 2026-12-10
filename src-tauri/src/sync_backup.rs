use aes_gcm::aead::{Aead, KeyInit, OsRng};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use pbkdf2::pbkdf2_hmac;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const PBKDF2_ITERATIONS: u32 = 120_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupBundle {
    pub version: u32,
    pub exported_at: u64,
    pub config: crate::config::AppConfig,
    pub subscriptions: Vec<crate::subscriptions::Subscription>,
    pub tasks_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptedBackupEnvelope {
    pub format: String,
    pub kdf: String,
    pub iterations: u32,
    pub salt_b64: String,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebDavConfig {
    pub url: String,
    pub username: String,
    pub password: String,
    pub passphrase: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupRestoreSummary {
    pub subscriptions_restored: usize,
    pub tasks_restored: bool,
    pub exported_at: u64,
}

pub fn collect_backup_bundle() -> BackupBundle {
    let config = crate::config::AppConfig::load();
    let subs_path = crate::subscriptions::subscriptions_path();
    let subscriptions = crate::subscriptions::load_subscriptions_from_path(&subs_path);
    let history_path = crate::task_store::task_history_path();
    let tasks_json = std::fs::read_to_string(&history_path).ok();
    let exported_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    BackupBundle {
        version: 1,
        exported_at,
        config,
        subscriptions,
        tasks_json,
    }
}

pub fn encrypt_backup_bundle(
    bundle: &BackupBundle,
    passphrase: &str,
) -> Result<EncryptedBackupEnvelope, String> {
    if passphrase.trim().len() < 4 {
        return Err("备份加密口令长度至少为 4 个字符".to_string());
    }
    let plaintext = serde_json::to_vec(bundle)
        .map_err(|e| format!("序列化备份数据失败: {e}"))?;

    let salt = uuid::Uuid::new_v4().as_bytes().to_vec();
    let mut key_bytes = [0u8; 32];
    pbkdf2_hmac::<Sha256>(passphrase.as_bytes(), &salt, PBKDF2_ITERATIONS, &mut key_bytes);

    let key = Key::<Aes256Gcm>::from_slice(&key_bytes);
    let cipher = Aes256Gcm::new(key);
    let nonce_uuid = uuid::Uuid::new_v4();
    let nonce_raw = &nonce_uuid.as_bytes()[..12];
    let nonce = Nonce::from_slice(nonce_raw);

    let ciphertext = cipher
        .encrypt(nonce, plaintext.as_ref())
        .map_err(|_| "加密备份数据失败".to_string())?;
    let _ = OsRng;

    Ok(EncryptedBackupEnvelope {
        format: "superdownloader-backup-v1".to_string(),
        kdf: "pbkdf2-hmac-sha256".to_string(),
        iterations: PBKDF2_ITERATIONS,
        salt_b64: STANDARD.encode(&salt),
        nonce_b64: STANDARD.encode(nonce_raw),
        ciphertext_b64: STANDARD.encode(ciphertext),
    })
}

pub fn decrypt_backup_envelope(
    envelope: &EncryptedBackupEnvelope,
    passphrase: &str,
) -> Result<BackupBundle, String> {
    if envelope.format != "superdownloader-backup-v1" {
        return Err("不支持的备份文件格式".to_string());
    }
    let salt = STANDARD
        .decode(&envelope.salt_b64)
        .map_err(|_| "备份文件 salt 损坏".to_string())?;
    let nonce_bytes = STANDARD
        .decode(&envelope.nonce_b64)
        .map_err(|_| "备份文件 nonce 损坏".to_string())?;
    let ciphertext = STANDARD
        .decode(&envelope.ciphertext_b64)
        .map_err(|_| "备份文件密文损坏".to_string())?;
    if nonce_bytes.len() != 12 {
        return Err("备份文件 nonce 长度无效".to_string());
    }

    let mut key_bytes = [0u8; 32];
    pbkdf2_hmac::<Sha256>(
        passphrase.as_bytes(),
        &salt,
        envelope.iterations.max(10_000),
        &mut key_bytes,
    );
    let key = Key::<Aes256Gcm>::from_slice(&key_bytes);
    let cipher = Aes256Gcm::new(key);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let plaintext = cipher
        .decrypt(nonce, ciphertext.as_ref())
        .map_err(|_| "解密失败：口令错误或备份文件已损坏".to_string())?;

    serde_json::from_slice(&plaintext).map_err(|e| format!("解析备份内容失败: {e}"))
}

pub fn export_encrypted_backup_to_file(path: &Path, passphrase: &str) -> Result<(), String> {
    let bundle = collect_backup_bundle();
    let envelope = encrypt_backup_bundle(&bundle, passphrase)?;
    let bytes = serde_json::to_vec_pretty(&envelope)
        .map_err(|e| format!("序列化加密备份失败: {e}"))?;
    crate::atomic_file::write(path, &bytes).map_err(|e| format!("写入备份文件失败: {e}"))
}

pub fn import_encrypted_backup_from_file(
    path: &Path,
    passphrase: &str,
) -> Result<BackupRestoreSummary, String> {
    let raw = std::fs::read(path).map_err(|e| format!("读取备份文件失败: {e}"))?;
    let envelope: EncryptedBackupEnvelope =
        serde_json::from_slice(&raw).map_err(|e| format!("备份文件格式无效: {e}"))?;
    let bundle = decrypt_backup_envelope(&envelope, passphrase)?;
    apply_backup_bundle(&bundle)
}

pub fn apply_backup_bundle(bundle: &BackupBundle) -> Result<BackupRestoreSummary, String> {
    let mut cfg = bundle.config.clone();
    if cfg.download_path.trim().is_empty() {
        cfg.download_path = crate::config::AppConfig::default().download_path;
    }
    cfg.save()?;

    let subs_path = crate::subscriptions::subscriptions_path();
    crate::subscriptions::persist_subscriptions_to_path(&subs_path, &bundle.subscriptions)?;

    let mut tasks_restored = false;
    if let Some(tasks_json) = bundle.tasks_json.as_deref() {
        let history_path = crate::task_store::task_history_path();
        crate::atomic_file::write(&history_path, tasks_json.as_bytes())
            .map_err(|e| format!("恢复历史任务失败: {e}"))?;
        tasks_restored = true;
    }

    Ok(BackupRestoreSummary {
        subscriptions_restored: bundle.subscriptions.len(),
        tasks_restored,
        exported_at: bundle.exported_at,
    })
}

pub async fn webdav_push_backup(dav: &WebDavConfig) -> Result<(), String> {
    let target_url = normalize_webdav_file_url(&dav.url)?;
    let bundle = collect_backup_bundle();
    let envelope = encrypt_backup_bundle(&bundle, &dav.passphrase)?;
    let payload = serde_json::to_vec_pretty(&envelope)
        .map_err(|e| format!("序列化 WebDAV 备份失败: {e}"))?;

    let config = crate::config::AppConfig::load();
    let proxy = config.resolve_proxy_for_url(&target_url);
    let client = sd_core::transfer::build_http_client(&proxy, "SuperDownloader/WebDAV")
        .map_err(|e| e.to_string())?;

    let resp = client
        .put(&target_url)
        .basic_auth(dav.username.trim(), Some(dav.password.as_str()))
        .header("Content-Type", "application/json")
        .body(payload)
        .send()
        .await
        .map_err(|e| format!("WebDAV 上传失败: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("WebDAV 服务器返回 HTTP {}", resp.status()));
    }
    Ok(())
}

pub async fn webdav_pull_backup(dav: &WebDavConfig) -> Result<BackupRestoreSummary, String> {
    let target_url = normalize_webdav_file_url(&dav.url)?;
    let config = crate::config::AppConfig::load();
    let proxy = config.resolve_proxy_for_url(&target_url);
    let client = sd_core::transfer::build_http_client(&proxy, "SuperDownloader/WebDAV")
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(&target_url)
        .basic_auth(dav.username.trim(), Some(dav.password.as_str()))
        .send()
        .await
        .map_err(|e| format!("WebDAV 拉取失败: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("WebDAV 服务器返回 HTTP {}", resp.status()));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("读取 WebDAV 响应失败: {e}"))?;
    let envelope: EncryptedBackupEnvelope =
        serde_json::from_slice(&bytes).map_err(|e| format!("解析远端备份格式失败: {e}"))?;
    let bundle = decrypt_backup_envelope(&envelope, &dav.passphrase)?;
    apply_backup_bundle(&bundle)
}

fn normalize_webdav_file_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let parsed = url::Url::parse(trimmed).map_err(|_| "无效的 WebDAV 地址".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("WebDAV 地址必须以 http:// 或 https:// 开头".to_string());
    }
    if trimmed.ends_with('/') {
        Ok(format!("{trimmed}superdownloader-backup.sdbackup.json"))
    } else if trimmed.ends_with(".json") {
        Ok(trimmed.to_string())
    } else {
        Ok(format!("{trimmed}/superdownloader-backup.sdbackup.json"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypts_and_decrypts_backup_bundle_with_passphrase() {
        let bundle = BackupBundle {
            version: 1,
            exported_at: 1765270000,
            config: crate::config::AppConfig::default(),
            subscriptions: Vec::new(),
            tasks_json: Some("[]".to_string()),
        };
        let env = encrypt_backup_bundle(&bundle, "s3cr3t-pass").unwrap();
        let restored = decrypt_backup_envelope(&env, "s3cr3t-pass").unwrap();
        assert_eq!(restored.exported_at, 1765270000);
        assert_eq!(restored.tasks_json.as_deref(), Some("[]"));

        assert!(decrypt_backup_envelope(&env, "wrong-pass").is_err());
    }
}
