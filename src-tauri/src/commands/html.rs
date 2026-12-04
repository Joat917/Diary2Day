use tauri::State;

use crate::{
    commands::run_blocking,
    error::AppError,
    export::{self, HtmlAsset},
    state::AppState,
};

#[tauri::command]
pub async fn html_export(
    state: State<'_, AppState>,
    target: String,
    html: String,
) -> Result<u64, AppError> {
    let st = state.inner().clone();
    run_blocking(st, move |_| export::write_html(&target, &html)).await
}

#[tauri::command]
pub async fn text_export(
    state: State<'_, AppState>,
    target: String,
    text: String,
) -> Result<u64, AppError> {
    let st = state.inner().clone();
    run_blocking(st, move |_| export::write_html(&target, &text)).await
}

#[tauri::command]
pub async fn html_assets_size(
    state: State<'_, AppState>,
    assets: Vec<HtmlAsset>,
) -> Result<u64, AppError> {
    let st = state.inner().clone();
    run_blocking(st, move |state| {
        export::html_assets_size(&state.paths.assets_dir, &assets)
    })
    .await
}

#[tauri::command]
pub async fn html_export_zip(
    state: State<'_, AppState>,
    target: String,
    html_name: String,
    html: String,
    assets: Vec<HtmlAsset>,
) -> Result<u64, AppError> {
    let st = state.inner().clone();
    run_blocking(st, move |state| {
        export::write_html_zip(
            &state.paths.assets_dir,
            &target,
            &html_name,
            &html,
            &assets,
        )
    })
    .await
}
