#include "star_find_core.h"
#include <iomanip>
#include <iostream>
#include <vector>
int main() {
  using namespace star_find;
  StarImage img;
  int x, y, r, peak, has_raw;
  double low, high;
  unsigned short limit;
  if (!(std::cin >> img.width >> img.height >> x >> y >> r >> peak >> low >>
        high >> limit >> img.bitsPerPixel >> img.pedestal >> has_raw))
    return 1;
  std::vector<unsigned short> data(img.width * img.height), raw(data.size());
  for (auto &v : data)
    std::cin >> v;
  img.data = data.data();
  if (has_raw) {
    for (auto &v : raw)
      std::cin >> v;
    img.raw = raw.data();
  }
  if (!std::cin)
    return 2;
  auto m = FindStar(img, x, y, r, peak ? Mode::Peak : Mode::Centroid, low, high,
                    limit);
  const char *names[] = {"Ok",     "Saturated", "LowSnr", "LowMass",
                         "LowHfd", "HighHfd",   "Error"};
  std::cout << std::setprecision(17) << names[int(m.result)] << " " << m.x
            << " " << m.y << " " << m.peakVal << " " << m.mass << " " << m.snr
            << " " << m.hfd << " " << m.found << "\n";
}
