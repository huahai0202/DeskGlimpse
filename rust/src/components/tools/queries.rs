//! Clipboard jobs belong to a panel session. Brightness scans belong to the
//! current display topology and remain useful after the popup closes.
use super::*;
impl Tools {
    pub fn clip_press(&mut self, cmd: &str, mouse: (f32, f32)) {
        self.drag_serial += 1;
        self.extra.press = self.clip_row(cmd).map(|_| mouse);
    }
    pub fn drag_clip(&mut self, cmd: &str, proxy: &Proxy) {
        let Some(row) = self.clip_row(cmd) else {
            return;
        };
        if let Some(path) = self.clip_path(cmd) {
            if crate::components::extras::drag_file(path).is_err() {
                self.clips["note"] = json!("无法拖出，请检查原文件");
            }
        } else if let Some(id) = row["id"].as_str() {
            let id = id.to_owned();
            let kind = s(&row["kind"]).to_owned();
            let tx = proxy.clone();
            let serial = self.drag_serial;
            self.clips["note"] = json!("正在准备，请保持按住…");
            std::thread::spawn(move || {
                let data = crate::clip_history::drag_content(&id, &kind);
                let _ = tx.send_event(Msg::ClipDrag(serial, data));
            });
        }
    }
    pub fn finish_clip_drag(
        &mut self,
        serial: u64,
        data: Option<crate::clip_history::DragContent>,
    ) {
        use crate::clip_history::DragContent;
        if serial != self.drag_serial || self.active != "clipboard" {
            return;
        }
        self.clips["note"] = json!("单击复制 · 按住拖出");
        if !crate::desktop::held() {
            return;
        }
        let ok = match data {
            Some(DragContent::Text(text)) => crate::components::extras::drag_text(&text).is_ok(),
            Some(DragContent::Png(bytes)) => crate::capture::drag_png(&bytes),
            None => false,
        };
        if !ok {
            self.clips["note"] = json!("无法拖出，请重新复制原内容");
        }
    }
    pub(super) fn clip_row(&self, cmd: &str) -> Option<&V> {
        let (seq, index) = cmd.strip_prefix("clipdrag:")?.split_once(':')?;
        if self.active != "clipboard"
            || self.clip_job
            || self.clip_sequence != seq.parse::<u32>().ok()?
        {
            return None;
        }
        self.rows().get(index.parse::<usize>().ok()?)
    }
    pub(super) fn clip_path(&self, cmd: &str) -> Option<&std::path::Path> {
        self.clip_row(cmd)?["path"]
            .as_str()
            .map(std::path::Path::new)
    }
    pub fn refresh_history(&mut self, proxy: &Proxy) {
        if self.active == "clipboard"
            && !self.clip_job
            && self.clip_sequence != crate::clip_history::sequence()
        {
            self.query_clipboard(None, proxy);
        }
    }
    pub(super) fn query_clipboard(&mut self, copy: Option<String>, proxy: &Proxy) {
        if self.clip_job {
            return;
        }
        self.clip_job = true;
        self.drag_serial += 1;
        self.clip_sequence = crate::clip_history::sequence();
        let filter = self.clip_type;
        let serial = self.generation;
        let tx = proxy.clone();
        std::thread::spawn(move || {
            let (data, images) = crate::clip_history::read(copy.as_deref(), filter);
            let _ = tx.send_event(Msg::Clipboard(serial, data, images));
        });
    }
    pub fn receive_clipboard(
        &mut self,
        serial: u64,
        data: V,
        images: crate::clip_history::Images,
    ) -> bool {
        if serial != self.generation || self.active != "clipboard" {
            return false;
        }
        self.clips = data;
        self.images = images;
        self.clip_job = false;
        self.page = self.page.min(self.pages() - 1);
        true
    }
    pub(super) fn query_brightness(&mut self, request: Option<(String, u32)>, proxy: &Proxy) {
        if self.light_job {
            return;
        }
        self.light_job = true;
        self.last_light = Some(Instant::now());
        let serial = self.display_generation;
        let tx = proxy.clone();
        std::thread::spawn(move || {
            let job = request.as_ref().map(|(key, n)| (key.as_str(), *n));
            let _ = tx.send_event(Msg::Brightness(serial, crate::brightness::scan(job)));
        });
    }
    pub fn receive_brightness(&mut self, serial: u64, data: V) {
        self.light_job = false;
        if self.display_generation != serial {
            return;
        }
        self.lights = data;
        self.page = self.page.min(self.pages() - 1);
    }
}
