use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::State;
use tauri_plugin_android_fs::{api::api_sync::AndroidFs, AndroidFsExt, FsUri};

use crate::commands::run_blocking;
use crate::error::AppError;
use crate::export::{self, BackupReport, ExportReport, ImportReport};
use crate::state::AppState;

type Fs = AndroidFs<tauri::Wry>;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedBackup {
    pub path: String,
}

fn android_err(context: &str, err: impl std::fmt::Display) -> AppError {
    AppError::new("android_io", context.to_string()).with_detail(err.to_string())
}

fn staging_dir(state: &AppState, name: &str) -> Result<PathBuf, AppError> {
    let dir = state.paths.cache_dir.join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir)?;
    }
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn clear_staging(state: &AppState, name: &str) {
    let _ = fs::remove_dir_all(state.paths.cache_dir.join(name));
}

fn safe_name(raw: &str) -> String {
    let name = raw.rsplit(['/', '\\']).next().unwrap_or(raw).trim();
    if name.is_empty() || name == "." || name == ".." {
        "Diary2Day-backup.zip".to_string()
    } else {
        name.to_string()
    }
}

fn copy_local_dir(api: &Fs, source: &Path, target: &FsUri) -> Result<(), AppError> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            let (child, _) = api
                .create_dir_all_and_return_relative_path(target, &name)
                .map_err(|err| android_err("无法在所选目录创建子文件夹", err))?;
            copy_local_dir(api, &path, &child)?;
        } else {
            let uri = api
                .create_new_file(target, &name, None)
                .map_err(|err| android_err("无法在所选目录创建文件", err))?;
            let mut out = api
                .open_file_writable(&uri)
                .map_err(|err| android_err("无法写入所选目录", err))?;
            let mut input = fs::File::open(&path)?;
            std::io::copy(&mut input, &mut out)?;
            out.flush()?;
        }
    }
    Ok(())
}

fn copy_saf_dir(api: &Fs, source: &FsUri, target: &Path) -> Result<(), AppError> {
    let entries = api
        .read_dir(source)
        .map_err(|err| android_err("无法读取所选文件夹", err))?;
    for entry in entries {
        let path = target.join(safe_name(entry.name()));
        if entry.is_dir() {
            fs::create_dir_all(&path)?;
            copy_saf_dir(api, entry.uri(), &path)?;
        } else {
            let mut input = api
                .open_file_readable(entry.uri())
                .map_err(|err| android_err("无法读取所选文件", err))?;
            let mut out = fs::File::create(&path)?;
            std::io::copy(&mut input, &mut out)?;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn data_export_android(
    state: State<'_, AppState>,
) -> Result<Option<ExportReport>, AppError> {
    let st = state.inner().clone();
    run_blocking(st, move |state| {
        let api = state.app.android_fs();
        let Some(tree) = api
            .picker()
            .pick_dir(None, false)
            .map_err(|err| android_err("无法打开目录选择器", err))?
        else {
            return Ok(None);
        };

        let staging = staging_dir(&state, "export")?;
        let report = export::export_dir(&state, &staging.to_string_lossy());
        let report = match report {
            Ok(report) => report,
            Err(err) => {
                clear_staging(&state, "export");
                return Err(err);
            }
        };

        let out_dir = PathBuf::from(&report.dir);
        let folder = out_dir
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Diary2Day".to_string());
        let written = api
            .create_new_dir_and_return_relative_path(&tree, &folder)
            .map_err(|err| android_err("无法在所选目录创建文件夹", err))
            .and_then(|(dir, relative)| {
                copy_local_dir(api, &out_dir, &dir)?;
                let base = api.get_name_or_last_path_segment(&tree);
                Ok(format!("{base}/{}", relative.to_string_lossy()))
            });
        clear_staging(&state, "export");

        Ok(Some(ExportReport {
            dir: written?,
            journals: report.journals,
            assets: report.assets,
        }))
    })
    .await
}

#[tauri::command]
pub async fn data_import_android(
    state: State<'_, AppState>,
) -> Result<Option<ImportReport>, AppError> {
    let st = state.inner().clone();
    run_blocking(st, move |state| {
        let api = state.app.android_fs();
        let Some(tree) = api
            .picker()
            .pick_dir(None, false)
            .map_err(|err| android_err("无法打开目录选择器", err))?
        else {
            return Ok(None);
        };

        let staging = staging_dir(&state, "import")?;
        let result = copy_saf_dir(api, &tree, &staging)
            .and_then(|_| export::import_dir(&state, &staging.to_string_lossy()));
        clear_staging(&state, "import");

        Ok(Some(result?))
    })
    .await
}

#[tauri::command]
pub async fn data_backup_android(
    state: State<'_, AppState>,
    password: Option<String>,
) -> Result<Option<BackupReport>, AppError> {
    let st = state.inner().clone();
    run_blocking(st, move |state| {
        let api = state.app.android_fs();
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
        let encrypted = password.is_some();
        let name = format!(
            "Diary2Day-Backup-{stamp}.{}",
            if encrypted { "ddbak" } else { "zip" }
        );
        let mime = if encrypted {
            "application/octet-stream"
        } else {
            "application/zip"
        };

        let Some(uri) = api
            .picker()
            .save_file(None, &name, Some(mime), false)
            .map_err(|err| android_err("无法打开保存对话框", err))?
        else {
            return Ok(None);
        };

        let staging = staging_dir(&state, "backup-out")?;
        let target = staging.join(&name);
        let result = export::backup(&state, &target.to_string_lossy(), password.as_deref())
            .and_then(|report| {
                let mut input = fs::File::open(&target)?;
                let mut out = api
                    .open_file_writable(&uri)
                    .map_err(|err| android_err("无法写入所选文件", err))?;
                std::io::copy(&mut input, &mut out)?;
                out.flush()?;
                Ok(BackupReport {
                    path: api.get_name_or_last_path_segment(&uri),
                    size: report.size,
                })
            });
        clear_staging(&state, "backup-out");

        Ok(Some(result?))
    })
    .await
}

#[tauri::command]
pub async fn image_export_android(
    state: State<'_, AppState>,
    name: String,
    data: String,
) -> Result<Option<String>, AppError> {
    let st = state.inner().clone();
    run_blocking(st, move |state| {
        let api = state.app.android_fs();
        let file = safe_name(&name);
        let file = if file.to_ascii_lowercase().ends_with(".png") {
            file
        } else {
            format!("{file}.png")
        };
        let Some(uri) = api
            .picker()
            .save_file(None, &file, Some("image/png"), false)
            .map_err(|err| android_err("无法打开保存对话框", err))?
        else {
            return Ok(None);
        };

        let bytes = export::decode_png(&data)?;
        let mut out = api
            .open_file_writable(&uri)
            .map_err(|err| android_err("无法写入所选文件", err))?;
        out.write_all(&bytes)?;
        out.flush()?;
        Ok(Some(api.get_name_or_last_path_segment(&uri)))
    })
    .await
}

#[tauri::command]
pub async fn images_export_android(
    state: State<'_, AppState>,
    names: Vec<String>,
    datas: Vec<String>,
) -> Result<Option<String>, AppError> {
    if names.len() != datas.len() || names.is_empty() {
        return Err(AppError::new("bad_request", "导出的图片清单不完整")
            .with_detail(format!("names {}, datas {}", names.len(), datas.len())));
    }
    let st = state.inner().clone();
    run_blocking(st, move |state| {
        let api = state.app.android_fs();
        let Some(tree) = api
            .picker()
            .pick_dir(None, false)
            .map_err(|err| android_err("无法打开目录选择器", err))?
        else {
            return Ok(None);
        };

        // 先全部解码，避免写到一半才发现某张图片坏了。
        let files = names
            .iter()
            .zip(datas.iter())
            .map(|(name, data)| {
                let file = safe_name(name);
                let file = if file.to_ascii_lowercase().ends_with(".png") {
                    file
                } else {
                    format!("{file}.png")
                };
                Ok((file, export::decode_png(data)?))
            })
            .collect::<Result<Vec<_>, AppError>>()?;

        for (file, bytes) in files {
            let uri = api
                .create_new_file(&tree, &file, Some("image/png"))
                .map_err(|err| android_err("无法在所选目录创建文件", err))?;
            let mut out = api
                .open_file_writable(&uri)
                .map_err(|err| android_err("无法写入所选文件", err))?;
            out.write_all(&bytes)?;
            out.flush()?;
        }
        Ok(Some(api.get_name_or_last_path_segment(&tree)))
    })
    .await
}

#[tauri::command]
pub async fn html_export_android(
    state: State<'_, AppState>,
    name: String,
    html: String,
) -> Result<Option<String>, AppError> {
    let st = state.inner().clone();
    run_blocking(st, move |state| {
        let api = state.app.android_fs();
        let file = safe_name(&name);
        let file = if file.to_ascii_lowercase().ends_with(".html") {
            file
        } else {
            format!("{file}.html")
        };
        let Some(uri) = api
            .picker()
            .save_file(None, &file, Some("text/html"), false)
            .map_err(|err| android_err("无法打开保存对话框", err))?
        else {
            return Ok(None);
        };

        let mut out = api
            .open_file_writable(&uri)
            .map_err(|err| android_err("无法写入所选文件", err))?;
        out.write_all(html.as_bytes())?;
        out.flush()?;
        Ok(Some(api.get_name_or_last_path_segment(&uri)))
    })
    .await
}

#[tauri::command]
pub async fn html_export_zip_android(
    state: State<'_, AppState>,
    name: String,
    html_name: String,
    html: String,
    assets: Vec<export::HtmlAsset>,
) -> Result<Option<String>, AppError> {
    let st = state.inner().clone();
    run_blocking(st, move |state| {
        let api = state.app.android_fs();
        let file = safe_name(&name);
        let file = if file.to_ascii_lowercase().ends_with(".zip") {
            file
        } else {
            format!("{file}.zip")
        };
        let Some(uri) = api
            .picker()
            .save_file(None, &file, Some("application/zip"), false)
            .map_err(|err| android_err("无法打开保存对话框", err))?
        else {
            return Ok(None);
        };

        let staging = staging_dir(&state, "html-out")?;
        let target = staging.join(&file);
        let result = export::write_html_zip(
            &state.paths.assets_dir,
            &target.to_string_lossy(),
            &html_name,
            &html,
            &assets,
        )
        .and_then(|_| {
            let mut input = fs::File::open(&target)?;
            let mut out = api
                .open_file_writable(&uri)
                .map_err(|err| android_err("无法写入所选文件", err))?;
            std::io::copy(&mut input, &mut out)?;
            out.flush()?;
            Ok(api.get_name_or_last_path_segment(&uri))
        });
        clear_staging(&state, "html-out");

        Ok(Some(result?))
    })
    .await
}

#[tauri::command]
pub async fn text_export_android(
    state: State<'_, AppState>,
    name: String,
    text: String,
    mime_type: String,
) -> Result<Option<String>, AppError> {
    let st = state.inner().clone();
    run_blocking(st, move |state| {
        let api = state.app.android_fs();
        let file = safe_name(&name);
        let Some(uri) = api
            .picker()
            .save_file(None, &file, Some(&mime_type), false)
            .map_err(|err| android_err("无法打开保存对话框", err))?
        else {
            return Ok(None);
        };
        let mut out = api
            .open_file_writable(&uri)
            .map_err(|err| android_err("无法写入所选文件", err))?;
        out.write_all(text.as_bytes())?;
        out.flush()?;
        Ok(Some(api.get_name_or_last_path_segment(&uri)))
    })
    .await
}

#[tauri::command]
pub async fn text_share_android(
    state: State<'_, AppState>,
    name: String,
    text: String,
    mime_type: String,
) -> Result<(), AppError> {
    let st = state.inner().clone();
    run_blocking(st, move |state| {
        let api = state.app.android_fs();
        let file = safe_name(&name);
        let staging = staging_dir(&state, "text-share")?;
        let path = staging.join(&file);
        fs::write(&path, text.as_bytes())?;
        let uri = api
            .get_uri_for_file_path(&path, Some(&mime_type))
            .map_err(|err| android_err("无法准备分享文件", err))?;
        api.opener()
            .share_file(&uri)
            .map_err(|err| android_err("无法打开分享面板", err))?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn html_share_android(
    state: State<'_, AppState>,
    name: String,
    html: String,
) -> Result<(), AppError> {
    let st = state.inner().clone();
    run_blocking(st, move |state| {
        let api = state.app.android_fs();
        let file = safe_name(&name);
        let file = if file.to_ascii_lowercase().ends_with(".html") {
            file
        } else {
            format!("{file}.html")
        };
        let staging = staging_dir(&state, "html-share")?;
        let path = staging.join(&file);
        fs::write(&path, html.as_bytes())?;
        let uri = api
            .get_uri_for_file_path(&path, Some("text/html"))
            .map_err(|err| android_err("无法准备分享文件", err))?;
        api.opener()
            .share_file(&uri)
            .map_err(|err| android_err("无法打开分享面板", err))?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn html_zip_share_android(
    state: State<'_, AppState>,
    name: String,
    html_name: String,
    html: String,
    assets: Vec<export::HtmlAsset>,
) -> Result<(), AppError> {
    let st = state.inner().clone();
    run_blocking(st, move |state| {
        let api = state.app.android_fs();
        let file = safe_name(&name);
        let file = if file.to_ascii_lowercase().ends_with(".zip") {
            file
        } else {
            format!("{file}.zip")
        };
        let staging = staging_dir(&state, "html-share")?;
        let path = staging.join(&file);
        export::write_html_zip(
            &state.paths.assets_dir,
            &path.to_string_lossy(),
            &html_name,
            &html,
            &assets,
        )?;
        let uri = api
            .get_uri_for_file_path(&path, Some("application/zip"))
            .map_err(|err| android_err("无法准备分享文件", err))?;
        api.opener()
            .share_file(&uri)
            .map_err(|err| android_err("无法打开分享面板", err))?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn images_share_android(
    state: State<'_, AppState>,
    names: Vec<String>,
    datas: Vec<String>,
) -> Result<(), AppError> {
    if names.len() != datas.len() || names.is_empty() {
        return Err(AppError::new("bad_request", "导出的图片清单不完整")
            .with_detail(format!("names {}, datas {}", names.len(), datas.len())));
    }
    let st = state.inner().clone();
    run_blocking(st, move |state| {
        let api = state.app.android_fs();
        let staging = staging_dir(&state, "image-share")?;
        let mut uris = Vec::with_capacity(names.len());
        for (name, data) in names.iter().zip(datas.iter()) {
            let file = safe_name(name);
            let file = if file.to_ascii_lowercase().ends_with(".png") {
                file
            } else {
                format!("{file}.png")
            };
            let path = staging.join(&file);
            fs::write(&path, export::decode_png(data)?)?;
            uris.push(
                api.get_uri_for_file_path(&path, Some("image/png"))
                    .map_err(|err| android_err("无法准备分享图片", err))?,
            );
        }
        api.opener()
            .share_files(uris.iter())
            .map_err(|err| android_err("无法打开分享面板", err))?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn images_gallery_android(
    state: State<'_, AppState>,
    names: Vec<String>,
    datas: Vec<String>,
) -> Result<usize, AppError> {
    if names.len() != datas.len() || names.is_empty() {
        return Err(AppError::new("bad_request", "导出的图片清单不完整")
            .with_detail(format!("names {}, datas {}", names.len(), datas.len())));
    }
    let st = state.inner().clone();
    run_blocking(st, move |state| {
        let api = state.app.android_fs();
        let storage = api.public_storage();
        if !storage
            .request_permission()
            .map_err(|err| android_err("无法申请相册权限", err))?
        {
            return Err(AppError::new("android_io", "没有相册写入权限"));
        }
        let files = names
            .iter()
            .zip(datas.iter())
            .map(|(name, data)| {
                let file = safe_name(name);
                let file = if file.to_ascii_lowercase().ends_with(".png") {
                    file
                } else {
                    format!("{file}.png")
                };
                Ok((file, export::decode_png(data)?))
            })
            .collect::<Result<Vec<_>, AppError>>()?;

        for (file, bytes) in &files {
            let uri = storage.create_new_file(
                None,
                tauri_plugin_android_fs::PublicImageDir::Pictures,
                format!("Diary2Day/{file}"),
                Some("image/png"),
            )
            .map_err(|err| android_err("无法在相册创建文件", err))?;
            let mut out = api
                .open_file_writable(&uri)
                .map_err(|err| android_err("无法写入相册文件", err))?;
            out.write_all(bytes)?;
            out.flush()?;
            storage
                .scan(&uri)
                .map_err(|err| android_err("无法登记相册文件", err))?;
        }
        Ok(files.len())
    })
    .await
}

#[tauri::command]
pub async fn data_pick_restore_android(
    state: State<'_, AppState>,
) -> Result<Option<PickedBackup>, AppError> {
    let st = state.inner().clone();
    run_blocking(st, move |state| {
        let api = state.app.android_fs();
        // 部分文件管理器把 zip 标注为 x-zip-compressed；MIME 过滤本身不保证精确匹配。
        let Some(uri) = api
            .picker()
            .pick_file(
                None,
                &[
                    "application/zip",
                    "application/x-zip-compressed",
                    "application/x-zip",
                    "application/octet-stream",
                ],
                false,
            )
            .map_err(|err| android_err("无法打开文件选择器", err))?
        else {
            return Ok(None);
        };

        let name = safe_name(&api.get_name_or_last_path_segment(&uri));
        let staging = staging_dir(&state, "restore-pick")?;
        let target = staging.join(&name);
        let copied = (|| -> Result<(), AppError> {
            let mut input = api
                .open_file_readable(&uri)
                .map_err(|err| android_err("无法读取所选备份文件", err))?;
            let mut out = fs::File::create(&target)?;
            std::io::copy(&mut input, &mut out)?;
            Ok(())
        })();
        if let Err(err) = copied {
            clear_staging(&state, "restore-pick");
            return Err(err);
        }

        Ok(Some(PickedBackup {
            path: target.to_string_lossy().into_owned(),
        }))
    })
    .await
}

#[tauri::command]
pub async fn data_restore_android(
    state: State<'_, AppState>,
    path: String,
    password: Option<String>,
) -> Result<ImportReport, AppError> {
    let st = state.inner().clone();
    run_blocking(st, move |state| {
        let result = export::restore(&state, &path, password.as_deref());
        // 失败时保留暂存备份包，便于升级后重试；下次选择备份时统一清空。
        if result.is_ok() {
            clear_staging(&state, "restore-pick");
        }
        result
    })
    .await
}