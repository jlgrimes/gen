use std::env;
use std::fs;
use std::process::Command;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: omr_debug <image.png|pdf> [output.png]");
        std::process::exit(1);
    }

    let input = &args[1];
    let base_name = input
        .trim_end_matches(".png")
        .trim_end_matches(".jpg")
        .trim_end_matches(".jpeg")
        .trim_end_matches(".pdf")
        .trim_end_matches(".PDF");

    let output = if args.len() > 2 {
        args[2].clone()
    } else {
        format!("{}_debug.png", base_name)
    };

    let data = if input.to_lowercase().ends_with(".pdf") {
        pdf_to_png(input)
    } else {
        fs::read(input).expect("Failed to read input image")
    };

    match gen_omr::debug_image(&data) {
        Ok(png) => {
            fs::write(&output, &png).expect("Failed to write output");
            eprintln!("Debug image written to {}", output);
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    }

    // Also print the recognition result
    match gen_omr::recognize(&data) {
        Ok(gen_source) => {
            println!("--- Gen output ---");
            println!("{}", gen_source);
        }
        Err(e) => {
            eprintln!("Recognition error: {}", e);
        }
    }
}

/// Convert the first page of a PDF to PNG bytes using available system tools.
fn pdf_to_png(path: &str) -> Vec<u8> {
    let abs_path = fs::canonicalize(path).expect("Failed to resolve PDF path");
    let tmp_dir = env::temp_dir().join("omr_debug_pdf");
    let _ = fs::create_dir_all(&tmp_dir);

    // Try macOS qlmanage first (built-in, no extra installs)
    let ql_result = Command::new("qlmanage")
        .args(["-t", "-s", "2000", "-o"])
        .arg(&tmp_dir)
        .arg(&abs_path)
        .output();

    if let Ok(out) = ql_result {
        if out.status.success() {
            // qlmanage creates <filename>.pdf.png in the output dir
            let filename = abs_path.file_name().unwrap().to_str().unwrap();
            let png_path = tmp_dir.join(format!("{}.png", filename));
            if let Ok(data) = fs::read(&png_path) {
                let _ = fs::remove_file(&png_path);
                eprintln!("Converted PDF to PNG via qlmanage");
                return data;
            }
        }
    }

    // Try pdftoppm (poppler, common via Homebrew)
    let ppm_out = tmp_dir.join("page");
    let pdftoppm_result = Command::new("pdftoppm")
        .args(["-png", "-r", "300", "-f", "1", "-l", "1"])
        .arg(&abs_path)
        .arg(&ppm_out)
        .output();

    if let Ok(out) = pdftoppm_result {
        if out.status.success() {
            let png_path = tmp_dir.join("page-1.png");
            // pdftoppm may also name it page-01.png
            let alt_path = tmp_dir.join("page-01.png");
            let p = if png_path.exists() {
                png_path
            } else {
                alt_path
            };
            if let Ok(data) = fs::read(&p) {
                let _ = fs::remove_file(&p);
                eprintln!("Converted PDF to PNG via pdftoppm");
                return data;
            }
        }
    }

    // Try ImageMagick
    let magick_out = tmp_dir.join("page.png");
    let magick_result = Command::new("magick")
        .args(["convert", "-density", "300"])
        .arg(format!("{}[0]", abs_path.display()))
        .arg(&magick_out)
        .output();

    if let Ok(out) = magick_result {
        if out.status.success() {
            if let Ok(data) = fs::read(&magick_out) {
                let _ = fs::remove_file(&magick_out);
                eprintln!("Converted PDF to PNG via ImageMagick");
                return data;
            }
        }
    }

    eprintln!("Could not convert PDF. Install pdftoppm (brew install poppler) or ImageMagick (brew install imagemagick).");
    std::process::exit(1);
}
