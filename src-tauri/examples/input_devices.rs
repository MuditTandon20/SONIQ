//! Lists the inputs that SONIQ sees, their names and formats. Never opens a microphone.
use cpal::traits::{DeviceTrait, HostTrait};

fn main() {
    let host = cpal::default_host();
    let default = host.default_input_device().and_then(|d| d.name().ok());
    println!("Windows default: {default:?}");
    for device in host.input_devices().into_iter().flatten() {
        println!("{:?}: {:?}", device.name(), device.default_input_config());
    }
}
