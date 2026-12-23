#[inline(always)]
pub fn transition(diagram_line: &'static str) {
    #[cfg(feature = "tracing")]
    tracing::debug!(target: super::TARGET, "{diagram_line}");
}

#[inline(always)]
pub fn enter(state: &'static str) {
    #[cfg(feature = "tracing")]
    tracing::trace!(target: super::TARGET, "enter {state}");
}

#[inline(always)]
pub fn exit(state: &'static str) {
    #[cfg(feature = "tracing")]
    tracing::trace!(target: super::TARGET, "exit {state}");
}
