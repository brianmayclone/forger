//! Asks the driver whether DLSS works here, without a picture.
fn main() {
    println!("extensions: {:?}", forger_dlss::instance_extensions());
}
