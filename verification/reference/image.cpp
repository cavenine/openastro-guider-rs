// Minimal full-frame adapters for the pinned image_math functions.
#include "phd.h"
#include <cstring>
#include <iostream>
#include <set>
using PixelValue = unsigned short;
struct wxSize {
  int x = 0, y = 0;
  int GetWidth() const { return x; }
  int GetHeight() const { return y; }
};
struct wxPoint {
  int x, y;
  wxPoint operator-(wxPoint o) const { return {x - o.x, y - o.y}; }
};
struct wxRect {
  int x = 0, y = 0, width = 0, height = 0;
  wxRect() = default;
  explicit wxRect(wxSize size) : width(size.x), height(size.y) {}
  int GetX() const { return x; }
  int GetY() const { return y; }
  int GetLeft() const { return x; }
  int GetTop() const { return y; }
  int GetWidth() const { return width; }
  int GetHeight() const { return height; }
  wxPoint GetLeftTop() const { return {x, y}; }
  bool IsEmpty() const { return !width; }
  void Offset(wxPoint p) {
    x += p.x;
    y += p.y;
  }
};
bool RectContains(wxRect r, wxPoint p) {
  return p.x >= r.x && p.x < r.x + r.width && p.y >= r.y &&
         p.y < r.y + r.height;
}
using DefectMap = std::vector<wxPoint>;
struct usImage {
  wxSize Size;
  wxRect LimitFrame, Subframe;
  std::vector<PixelValue> values;
  PixelValue *ImageData = nullptr;
  PixelValue MedianADU = 0, Pedestal = 0;
  bool Init(wxSize s) {
    Size = s;
    values.resize(s.x * s.y);
    ImageData = values.data();
    return false;
  }
  void Clear() { std::fill(values.begin(), values.end(), 0); }
  void SwapImageData(usImage &other) {
    values.swap(other.values);
    ImageData = values.data();
  }
  PixelValue &Pixel(int x, int y) const { return ImageData[y * Size.x + x]; }
  void read(wxSize size) {
    Init(size);
    for (auto &v : values)
      std::cin >> v;
    auto ordered = values;
    std::sort(ordered.begin(), ordered.end());
    MedianADU = ordered[ordered.size() / 2];
  }
};
bool IsLightFrameCompatibleWithDarkFrame(usImage &a, const usImage &b) {
  return a.Size.x == b.Size.x && a.Size.y == b.Size.y;
}
struct Alerts {
  void Alert(const char *) { std::abort(); }
} alerts, *pFrame = &alerts;
#define _(text) text
#include "kernels.inc"

void emit(std::string label, const std::vector<PixelValue> &data) {
  std::cout << label;
  for (auto v : data)
    std::cout << ' ' << v;
  std::cout << '\n';
}
int main() {
  wxSize size;
  int dark_present, count;
  if (!(std::cin >> size.x >> size.y >> dark_present >> count))
    return 1;
  usImage light, tmp;
  light.read(size);
  tmp.Init(size);
  Median3(tmp.ImageData, light.ImageData, size, wxRect(size));
  emit("median", tmp.values);
  for (int b : {2, 3, 4}) {
    // Never enter unsafe partial-block paths.
    if (size.x % b || size.y % b)
      continue;
    std::vector<PixelValue> result(size.x / b * (size.y / b));
    BinPixels(result.data(), light.ImageData, size, b);
    emit("bin" + std::to_string(b), result);
  }
  if (size.x >= 16) {
    MedianFilter(tmp, light, 15);
    emit("baseline", tmp.values);
    BadPxSet hot;
    for (int i = 0; i < size.x * size.y; i++) {
      int delta = light.values[i] - tmp.values[i];
      if (delta > 0)
        hot.insert(BadPx(i % size.x, i / size.x, delta));
    }
    std::vector<PixelValue> locations;
    for (auto p : hot)
      locations.push_back(p.y * size.x + p.x);
    emit("positive_set", locations);
  }
  usImage copy;
  copy.Init(size);
  std::copy(light.values.begin(), light.values.end(), copy.values.begin());
  QuickLRecon(copy);
  emit("mean", copy.values);
  if (dark_present) {
    usImage dark;
    dark.read(size);
    if (Subtract(light, dark))
      return 2;
    emit("pedestal", {light.Pedestal});
    emit("corrected", light.values);
  }
  if (count) {
    DefectMap map(count);
    for (auto &p : map)
      std::cin >> p.x >> p.y;
    if (RemoveDefects(light, map))
      return 3;
    emit("repaired", light.values);
  }
  return std::cin ? 0 : 4;
}
