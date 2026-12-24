// Normalized coordinates: Z rises, X follows the wind, camera looks along +Y.
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <dispatch/dispatch.h>

namespace {
struct Point {
    float x, y, z;
    Point operator+(Point b) const { return {x + b.x, y + b.y, z + b.z}; }
    Point operator*(float k) const { return {x * k, y * k, z * k}; }
};

float saturate(float x) { return std::clamp(x, 0.f, 1.f); }
float smooth(float x) { x = saturate(x); return x * x * (3 - 2 * x); }
float mix(float a, float b, float f) { return a + f * (b - a); }
float sq(float x) { return x * x; }

// Stationary, seeded noise lattice. Rotate between octaves to break grid alignment.
const auto lattice = [] {
    std::array<float, 64 * 64 * 64> a;
    uint32_t seed = 740381;
    for (auto &v : a) {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        v = (seed >> 8) / 8388608.f - 1.f;
    }
    return a;
}();

float noise(Point p) {
    int x = std::floor(p.x), y = std::floor(p.y), z = std::floor(p.z);
    float u = smooth(p.x - x), v = smooth(p.y - y), w = smooth(p.z - z);
    auto row = [&](int j, int k) {
        const float *r = lattice.data() + (k & 63) * 4096 + (j & 63) * 64;
        return mix(r[x & 63], r[(x + 1) & 63], u);
    };
    return mix(mix(row(y,z), row(y+1,z), v), mix(row(y,z+1), row(y+1,z+1), v), w);
}

Point warp(Point p) {
    return {noise(p), noise(p + Point{9,17,4}), noise(p + Point{19,4,13})};
}

Point octave(Point p) {
    return Point{.8f*p.y + .6f*p.z, -.8f*p.x + .36f*p.y - .48f*p.z,
                 -.6f*p.x - .48f*p.y + .64f*p.z} * 2.07f + Point{7,5,3};
}

struct Thermal { Point center, radii; float speed, drift; };
constexpr Thermal cells[] = {
    {{-.172, .00,.135}, {.086,.080,.081}, .038,.012},
    {{-.151,-.04,.222}, {.077,.085,.111}, .080,.034},
    {{-.207, .04,.286}, {.104,.109,.100}, .068,.022},
    {{-.078, .05,.358}, {.130,.151,.147}, .114,.049},
    {{-.147,-.11,.409}, {.115,.100,.117}, .129,.036},
    {{-.232, .01,.471}, {.094,.089,.106}, .112,.038},
    {{-.063, .02,.551}, {.181,.157,.177}, .155,.055},
    {{ .057,-.10,.479}, {.147,.115,.112}, .093,.062},
    {{ .116, .06,.601}, {.179,.150,.146}, .133,.089},
    {{ .251, .03,.642}, {.108,.102,.099}, .105,.116},
    {{ .041, .00,.716}, {.141,.142,.123}, .130,.092},
    {{-.068,-.06,.700}, {.103,.102,.099}, .137,.060},
    {{ .178,-.06,.765}, {.085,.090,.082}, .102,.105},
    {{ .321, .04,.696}, {.061,.062,.062}, .066,.084},
    {{-.279, .02,.210}, {.065,.059,.046}, .042,.010},
    {{-.224,-.10,.550}, {.069,.066,.079}, .127,.036},
    {{-.105,-.15,.594}, {.087,.065,.101}, .155,.017},
    {{ .048,-.18,.544}, {.103,.093,.091}, .112,.075},
    {{ .126,-.14,.668}, {.094,.066,.095}, .142,.095},
    {{-.080,-.13,.300}, {.055,.058,.067}, .096,.047},
    {{ .021,-.055,.305}, {.059,.060,.077}, .074,.072},
    {{-.300, .032,.416}, {.050,.053,.065}, .099,.007},
    {{ .234, .064,.510}, {.065,.052,.048}, .098,.102},
    {{-.204, .023,.667}, {.052,.069,.060}, .112,.038},
    {{-.133, .044,.744}, {.059,.053,.041}, .104,.055},
    {{ .293,-.004,.771}, {.037,.048,.035}, .092,.115},
    {{-.181,-.041,.350}, {.064,.080,.062}, .081,.031},
};

float density(Point p, float t, const Thermal *lobes) {
    float edge = smooth((.46f - std::abs(p.x)) * 10) * smooth((.46f - std::abs(p.z-.5f)) * 10);
    edge *= smooth((.365f - std::abs(p.y)) * 15);
    if (edge == 0) return 0;
    // Backtrace updraft and lateral entrainment. The cap rolls outward on both sides.
    float h = p.z, side = p.x + .15f - .30f*h*h;
    float core = std::exp(-21.f * (sq(side) + sq(p.y)));
    float roll = std::exp(-26.f * sq(h-.69f));
    Point flow{.035f + .10f*h + .52f*side*roll, .34f*p.y*roll, .025f + .205f*core - .05f*roll};
    Point q = p + flow * -t + Point{2.37f, 4.29f, .73f};
    Point a = warp(q * 5.7f + Point{0,.29f*t,0});
    Point b = warp(octave((q + a * .076f) * 6.2f));
    Point c = warp((q + a * .077f + b * .038f) * 28.f);
    Point d = warp(octave((q + b * .022f + c * .011f) * 35.f));
    Point offset = a * .058f + b * .042f + c * .025f + d * .011f;
    Point r = p + offset;
    float field = -2;
    for (size_t i=0; i<std::size(cells); ++i) {
        const auto &l = lobes[i];
        float f = 1 - (sq((r.x-l.center.x)*l.radii.x) + sq((r.y-l.center.y)*l.radii.y) + sq((r.z-l.center.z)*l.radii.z));
        float k = std::max(0.f, .36f - std::abs(field-f));
        field = std::max(field,f) + k*k/1.44f;
    }
    if (field < -1.4f) return 0;
    Point detail = (q + offset * .60f) * 26.f;
    float billow = 0, amp = 1.05f;
    for (int i=0; i<5; ++i) {
        billow += amp * (.35f - std::abs(noise(detail)));
        amp *= .68f;
        detail = octave(detail);
    }
    float f = field + 1.27f*billow + .46f*b.y + .37f*c.z + .22f*d.x - .13f;
    float body = smooth((f-.045f)*1.65f);
    float veil = smooth((f+.66f)*1.30f);
    return edge * (body*(16.f+17.f*saturate(.45f+billow+a.x)) + 2.35f*veil) * (1.42f-.66f*h);
}
} // namespace

extern "C" void plume(float *grid, int n, float phase) {
    float t = phase - .5f;
    std::array<Thermal, std::size(cells)> lobes;
    for (size_t i=0; i<lobes.size(); ++i) {
        Thermal l = cells[i];
        l.center = l.center + Point{l.drift*t, .018f*std::sin(5*t+i), l.speed*t};
        float scale = 1 + t * (.10f + .16f*std::sin(2.5f*i));
        l.radii = {1/(scale*l.radii.x), 1/(scale*l.radii.y), 1/(scale*l.radii.z)};
        lobes[i] = l;
    }
    const auto *data = lobes.data();
    dispatch_apply(n, DISPATCH_APPLY_AUTO, ^(size_t x) {
        for (int y=0; y<n*3/4; ++y) {
            float *line = grid + (x*(n*3/4) + y)*n;
            for (int z=0; z<n; ++z) {
                Point p{(x+.5f)/n-.5f, (y+.5f)/n-.375f, (z+.5f)/n};
                line[z] = density(p,t,data);
            }
        }
    });
}

// Integrate optical depth from the low western sun. The two-slice stencil
// softens the penumbra with distance. A second sweep integrates skylight.
extern "C" void expose_card(const float *grid, float *sun, float *rgba, int n) {
    const int depth = n*3/4, plane = n*depth;
    const float dx = 1.302f/n;
    for (int x=1; x<n; ++x) {
        const auto *prev = sun + (x-1)*plane;
        const auto *rho = grid + (x-1)*plane;
        auto *out = sun + x*plane;
        for (int i=n; i<plane-1; ++i) {
            float low = mix(prev[i], prev[i+1], .78f);
            float high = mix(prev[i-n], prev[i-n+1], .78f);
            out[i] = mix(low, high, .31f) + rho[i]*dx;
        }
    }
    dispatch_apply(n, DISPATCH_APPLY_AUTO, ^(size_t x) {
        for (int y=0; y<depth; ++y) {
            float sky = 0;
            int base = x*plane + y*n;
            for (int z=n-1; z>=0; --z) {
                float mass = grid[base+z]/n;
                sky += mass;
                if (mass <= 0) continue;
                float *pixel = rgba + 4*((n-1-z)*n+x);
                float weight = (1-pixel[3]) * (-std::expm1(-mass));
                if (weight < .000001f) continue;
                float tau = sun[base+z] + mass*.5f;
                float beam = std::exp(-tau*1.22f);
                float diffuse = std::exp(-tau*.29f);
                float blue = std::exp(-sky*.68f);
                float warmth = smooth((.55f - float(z)/n)*2.5f);
                float soot = 1 - .40f*warmth;
                pixel[0] += weight * (.026f + .010f*warmth + soot*(.074f*blue + .170f*diffuse + .90f*beam));
                pixel[1] += weight * (.024f + .003f*warmth + soot*(.093f*blue + .109f*diffuse + .61f*beam));
                pixel[2] += weight * (.027f + soot*(.129f*blue + .068f*diffuse + .34f*beam));
                pixel[3] += weight;
            }
        }
    });
}
