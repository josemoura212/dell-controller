use std::borrow::Cow;

use gpui_kit::assets::Assets;
use gpui_kit::{AssetSource, Result, SharedString};

pub(crate) const ALIEN_CABECA: &str = "alien/cabeca.svg";
pub(crate) const ALIEN_OLHOS: &str = "alien/olhos.svg";

const CABECA: &[u8] = include_bytes!("../assets/alien-cabeca.svg");
const OLHOS: &[u8] = include_bytes!("../assets/alien-olhos.svg");

#[derive(Debug)]
pub(crate) struct Recursos;

impl AssetSource for Recursos {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match path {
            ALIEN_CABECA => Ok(Some(Cow::Borrowed(CABECA))),
            ALIEN_OLHOS => Ok(Some(Cow::Borrowed(OLHOS))),
            _ => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Assets.list(path)
    }
}
