#[cfg(windows)]
fn main() -> Result<(), lyra_taskbar::Error> {
    let times = std::env::args().nth(1).and_then(|text| text.parse().ok()).unwrap_or(3);
    let mut prober = lyra_taskbar::Prober::new()?;
    let taskbar = lyra_taskbar::Taskbar::find(1).expect("a taskbar");
    let started = std::time::Instant::now();
    let mut space = None;
    for _ in 0..times {
        space = prober.measure(taskbar)?;
    }
    println!("{space:?}, {times} times in {:?}", started.elapsed());
    println!("light theme: {}", lyra_taskbar::is_light());
    Ok(())
}

#[cfg(not(windows))]
fn main() {}
