use super::*;

pub(crate) type RgbTrial = Option<([f32; 4], Option<ImageBuffer>)>;

pub(crate) type Channel<T> = (SyncSender<Result<T, String>>, Receiver<Result<T, String>>);
