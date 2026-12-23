/// What one provider tells its host, in the words of its CLI.
pub struct SessionMessages {
    pub images_unsupported: &'static str,
    pub inactivity: &'static str,
    pub no_session: &'static str,
    pub prompt_write_log: &'static str,
    pub session_id_dropped: &'static str,
    pub startup_silence: &'static str,
    pub stderr_log: &'static str,
    pub turn_running: &'static str,
}
