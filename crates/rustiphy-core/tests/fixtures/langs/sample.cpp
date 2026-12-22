#include <vector>
#include "engine.hpp"

namespace app {

class Shape : public Base, private ns::Mixin {
public:
    virtual ~Shape() {}
    int area() const { return width() * 2; }
    int width() const;
};

struct Box final : Shape {
    Box(int w) : w_(w) {}
    int w_;
};

enum class Mode { A, B };
using Alias = std::vector<int>;

int Shape::width() const {
    return this->area() + clampValue(3);
}

template <typename T>
T clampValue(T v) {
    other.run(v);
    Shape::make();
    return v;
}

}  // namespace app
