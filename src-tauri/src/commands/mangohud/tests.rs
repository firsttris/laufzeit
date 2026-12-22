use super::render_conf;
use crate::models::MangoHudLayout;

#[test]
fn renders_enabled_mangohud_fields_and_layout() {
    let layout = MangoHudLayout {
        position: "bottom-right".to_string(),
        theme_color: "00ff88".to_string(),
        background_alpha: 0.8,
        round_corners: true,
        show_ram: true,
        show_vram: true,
        show_gamemode: true,
        show_driver: true,
        horizontal: true,
        ..MangoHudLayout::default()
    };

    assert_eq!(
        render_conf(&layout),
        "fps=1\nframetime=1\nframe_timing=1\ncpu_stats=1\ngpu_stats=1\nram\nvram\ncpu_temp\ngpu_temp\ngamemode\nvulkan_driver\nhorizontal\nposition=bottom-right\nbackground_alpha=0.8\ntext_color=00ff88\nround_corners=10\n"
    );
}

#[test]
fn turns_off_what_mangohud_shows_by_default() {
    let layout = MangoHudLayout {
        show_fps: false,
        show_frametime: false,
        show_cpu: false,
        show_gpu: false,
        show_temps: false,
        round_corners: false,
        ..MangoHudLayout::default()
    };

    assert_eq!(
        render_conf(&layout),
        "fps=0\nframetime=0\nframe_timing=0\ncpu_stats=0\ngpu_stats=0\nposition=top-left\nbackground_alpha=0.4\ntext_color=ffffff\n"
    );
}

#[test]
fn text_settings_cannot_add_lines() {
    let layout = MangoHudLayout {
        position: "top-left\nfps_limit=1".to_string(),
        theme_color: "ffffff\r\nlog_duration=0".to_string(),
        ..MangoHudLayout::default()
    };
    let conf = render_conf(&layout);
    assert!(conf.contains("position=top-leftfps_limit=1\n"));
    assert!(conf.contains("text_color=fffffflog_duration=0\n"));
    assert!(!conf
        .lines()
        .any(|line| line.starts_with("fps_limit") || line.starts_with("log_duration")));
}
