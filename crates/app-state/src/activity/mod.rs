mod actions;
pub mod feed;
mod link;
pub mod server;
pub mod service;

pub use feed::{Actor, Entry, Filter, Kind};
pub use link::{ActivityLink, AppLinkRule};
pub use service::ActivityCenter;

use crate::notify::Preview;

const IMAGE_LABEL: &str = "Image";

pub(crate) fn preview_label(preview: &Preview) -> String {
    match preview {
        Preview::Text(text) => text.clone(),
        Preview::Image => IMAGE_LABEL.to_owned(),
    }
}
