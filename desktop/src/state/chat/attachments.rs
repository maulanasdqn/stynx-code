use std::sync::Arc;

use base64::Engine as _;
use gpui_kit::{Context, Image, ImageFormat, PathPromptOptions};

use crate::domain::models::ImagePayload;
use crate::runtime;

use super::ChatState;

const MAX_IMAGE_BYTES: usize = 20 * 1024 * 1024;
const IMAGE_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];

#[derive(Clone)]
pub struct Attachment {
    pub id: u64,
    pub payload: ImagePayload,
    pub image: Arc<Image>,
}

impl Attachment {
    pub fn decode(id: u64, payload: ImagePayload) -> Option<Self> {
        let bytes = base64::engine::general_purpose::STANDARD.decode(&payload.data).ok()?;
        let format = match payload.media_type.as_str() {
            "image/jpeg" => ImageFormat::Jpeg,
            "image/gif" => ImageFormat::Gif,
            "image/webp" => ImageFormat::Webp,
            _ => ImageFormat::Png,
        };
        Some(Self { id, payload, image: Arc::new(Image::from_bytes(format, bytes)) })
    }

    fn from_image(id: u64, image: &Image) -> Option<Self> {
        let media_type = match image.format {
            ImageFormat::Png => "image/png",
            ImageFormat::Jpeg => "image/jpeg",
            ImageFormat::Gif => "image/gif",
            ImageFormat::Webp => "image/webp",
            _ => return None,
        };
        let payload = ImagePayload {
            media_type: media_type.into(),
            data: base64::engine::general_purpose::STANDARD.encode(&image.bytes),
        };
        Some(Self { id, payload, image: Arc::new(Image::from_bytes(image.format, image.bytes.clone())) })
    }
}

impl ChatState {
    pub fn attachments(&self) -> &[Attachment] {
        &self.attachments
    }

    pub fn take_attachments(&mut self) -> Vec<Attachment> {
        std::mem::take(&mut self.attachments)
    }

    pub fn remove_attachment(&mut self, id: u64, cx: &mut Context<Self>) {
        self.attachments.retain(|image| image.id != id);
        cx.notify();
    }

    pub fn attach_clipboard_image(&mut self, image: &Image, cx: &mut Context<Self>) -> bool {
        let id = self.next_id();
        match Attachment::from_image(id, image) {
            Some(attachment) => {
                self.attachments.push(attachment);
                cx.notify();
                true
            }
            None => false,
        }
    }

    pub fn pick_images(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach".into()),
        });
        cx.spawn(async move |this, cx| {
            let paths = picked.await.ok().and_then(Result::ok).flatten().unwrap_or_default();
            let images = runtime::run_blocking(move || {
                Ok(paths.iter().filter_map(|path| read_image(path).ok()).collect::<Vec<_>>())
            })
            .await
            .unwrap_or_default();
            this.update(cx, |chat, cx| {
                for payload in images {
                    let id = chat.next_id();
                    if let Some(attachment) = Attachment::decode(id, payload) {
                        chat.attachments.push(attachment);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

fn read_image(path: &std::path::Path) -> Result<ImagePayload, String> {
    let extension = path
        .extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if !IMAGE_EXTENSIONS.contains(&extension.as_str()) {
        return Err("not an image".into());
    }
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("image is larger than 20 MB".into());
    }
    let media_type = match extension.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => "image/png",
    };
    Ok(ImagePayload {
        media_type: media_type.into(),
        data: base64::engine::general_purpose::STANDARD.encode(bytes),
    })
}
