//! Stand-in until the window side is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape { Window, Borderless, Full }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mode { pub size: [u32; 2], pub hertz: u32 }
#[derive(Clone)]
pub struct Screen { pub key: String, pub name: String, pub size: [u32; 2], pub modes: Vec<Mode> }
pub fn screens() -> Vec<Screen> {
    if std::env::var_os("FORGER_SCREENS").is_none() { return Vec::new(); }
    let mode = |w, h, hertz| Mode { size: [w, h], hertz };
    vec![Screen { key: "a".into(), name: "Studio 27".into(), size: [5120, 2880], modes: vec![mode(5120, 2880, 60), mode(2560, 1440, 120), mode(2560, 1440, 60), mode(1920, 1080, 60)] }, Screen { key: "b".into(), name: "Notebook".into(), size: [1920, 1200], modes: vec![mode(1920, 1200, 60)] }]
}
pub fn changes_modes() -> bool { true }
thread_local! { static SHAPE: std::cell::Cell<Shape> = const { std::cell::Cell::new(Shape::Window) }; }
pub fn wear(shape: Shape, _: Option<&str>, _: Option<Mode>) -> Result<Shape, String> { SHAPE.set(shape); Ok(shape) }
pub fn shape() -> Shape { SHAPE.get() }
pub fn points() -> [u32; 2] { let (w, h) = forger_platform::window::size(); [w, h] }
pub fn limit(_most: Option<u32>) {}
