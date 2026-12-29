pub mod remote;

#[allow(clippy::all, clippy::disallowed_types, clippy::too_many_lines)]
pub mod wire {
    tonic::include_proto!("twodue");
}

pub const MESSAGE_BYTES_MAX: u32 = 64 * 1024 * 1024;

pub fn message_bytes_max_pure() -> usize {
    usize::try_from(MESSAGE_BYTES_MAX).expect("limit fits in usize")
}
