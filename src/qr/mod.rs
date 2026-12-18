//! QR: pembuat (SVG satu path) dan pemindai kamera (BarcodeDetector, cadangan jsQR).
pub mod make;
pub mod scanner;
pub use make::{make_qr, qr_path};
pub use scanner::Scanner;
