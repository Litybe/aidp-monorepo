/// Utilization set aside per launch, for each rate window.
#[derive(Debug, Clone, Copy)]
pub struct LaunchReserves {
    pub five_hour: f64,
    pub seven_day: f64,
}
