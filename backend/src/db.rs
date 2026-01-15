use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use crate::{Hash, UploadInfo};

type UploadsMap = Arc<Mutex<HashMap<Hash, UploadInfo>>>;

static UPLOADS: OnceLock<UploadsMap> = OnceLock::new();

fn get_uploads() -> &'static UploadsMap {
    UPLOADS.get_or_init(|| {
        let map = HashMap::new();
        Arc::new(Mutex::new(map))
    })
}

pub fn get_upload(hash: &Hash) -> Option<UploadInfo> {
    let uploads = get_uploads().lock().unwrap();
    uploads.get(hash).cloned()
}

pub fn save_upload(hash: Hash, upload: UploadInfo) {
    let mut uploads = get_uploads().lock().unwrap();
    uploads.insert(hash, upload);
}
