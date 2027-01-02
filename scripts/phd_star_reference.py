"""Build the pinned PHD2 single-star finder in a caller-owned scratch directory."""

from pathlib import Path
import subprocess
import tempfile
from oracle import compile_cpp, pinned


def build(work: Path) -> Path:
    work.mkdir(parents=True, exist_ok=True)
    folder = Path(tempfile.mkdtemp(dir=work.resolve(), prefix="phd-"))
    # Keep the original notices, Star declarations and explicit-seed overload.
    header = pinned("phd2", "src/star.h").split(b"class GuideStar :")[0]
    finder = pinned("phd2", "src/star.cpp").split(
        b"bool Star::Find(const usImage *pImg, int searchRegion, FindMode"
    )[0]
    (folder / "star.h").write_bytes(header + b"#endif\n")
    (folder / "point.h").write_text(POINT)
    (folder / "phd.h").write_text(SHIM)
    (folder / "finder.cpp").write_bytes(finder + MAIN.encode())
    return compile_cpp(folder / "phd-star", folder / "finder.cpp")


POINT = """
struct PHD_Point {
    double X, Y;
    bool valid = false;
    void Invalidate() { valid = false; }
    bool IsValid() const { return valid; }
    void SetXY(double x, double y) { X = x; Y = y; valid = true; }
};
"""

SHIM = """
#include <cmath>
#include <iomanip>
#include <iostream>
#include <vector>
#define wxMax std::max
#define wxMin std::min
#define ERROR_INFO(message) wxString{}
#define POSSIBLY_UNUSED(value) (void)(value)
struct wxString { static int Format(const char*, ...) { return 0; } };
struct Logger { void Write(int) {} } Debug;
struct wxPoint {
    int x, y;
    wxPoint(int x = 0, int y = 0) : x(x), y(y) {}
};
struct Rectangle {
    int x = 0, y = 0, width = 0, height = 0;
    bool IsEmpty() const { return width == 0 || height == 0; }
    int GetWidth() const { return width; }
    int GetHeight() const { return height; }
    int GetLeft() const { return x; }
    int GetRight() const { return x + width - 1; }
    int GetTop() const { return y; }
    int GetBottom() const { return y + height - 1; }
};
struct usImage {
    Rectangle Size, Subframe;
    unsigned FrameNum = 0, BitsPerPixel, Pedestal;
    const unsigned short* ImageData;
};
#include "star.h"
"""

MAIN = r"""
int main() {
    usImage image;
    int x, y, radius, peak, raw;
    double low, high;
    unsigned short limit;
    if (!(std::cin >> image.Size.width >> image.Size.height >> x >> y >> radius
          >> peak >> low >> high >> limit >> image.BitsPerPixel >> image.Pedestal >> raw)
          || raw || image.Size.width <= 0 || image.Size.height <= 0
          || image.Size.width > 16384 || image.Size.height > 16384)
        return 1;
    std::vector<unsigned short> pixels(image.Size.width * image.Size.height);
    for (auto& pixel : pixels)
        if (!(std::cin >> pixel)) return 2;
    image.ImageData = pixels.data();
    Star star;
    star.PeakVal = 0; // Upstream leaves this unset on invalid coordinates.
    bool found = star.Find(&image, radius, x, y, peak ? Star::FIND_PEAK : Star::FIND_CENTROID,
                           low, high, limit, Star::FIND_LOGGING_MINIMAL);
    const char* names[] = {"Ok", "Saturated", "LowSnr", "LowMass", "LowHfd", "HighHfd",
                           "TooNearEdge", "MassChange", "Error"};
    std::cout << std::setprecision(17) << names[star.GetError()] << " " << star.X << " "
              << star.Y << " " << star.PeakVal << " " << star.Mass << " " << star.SNR
              << " " << star.HFD << " " << found << "\n";
}
"""


def main():
    with tempfile.TemporaryDirectory() as work:
        binary = build(Path(work))
        pixels = [0] * 2500
        pixels[1275:1277] = [60, 40]
        request = [50, 50, 25, 25, 10, 0, 0, 99, 65535, 16, 0, 0] + pixels
        line = subprocess.check_output(
            [binary], input=" ".join(map(str, request)), text=True, timeout=5
        )
        status, x, y, peak, mass, snr, hfd, found = line.split()
        if (status, float(x), float(y), int(peak), float(mass), found) != (
            "Ok",
            25.4,
            25,
            60,
            100,
            "1",
        ):
            raise SystemExit(f"Unexpected PHD2 pair measurement: {line}")
        print(line, end="")


if __name__ == "__main__":
    main()
