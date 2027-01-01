// The cape of the hero "E" as a real cloth: 208 points that hang from his shoulders and know nothing else of him. They
// fall, take the wind, trail behind what he does and lie against his body. Nothing in here knows the game: the same
// code runs in kara_e.asi and in denetim/pelerin.
//
// Two spaces.  BODY: the model's own (x to his left, -y to the front, z up).  AIR: the world's axes, with him at the
// middle and moving along with him; what he does to the cloth by speeding up comes as a push, and his speed as wind.
#pragma once
#include <math.h>
#include <string.h>
#include "pelerin_veri.h"

namespace cape {

struct V3 { float x, y, z; };
static inline V3 operator+(V3 a, V3 b) { return { a.x + b.x, a.y + b.y, a.z + b.z }; }
static inline V3 operator-(V3 a, V3 b) { return { a.x - b.x, a.y - b.y, a.z - b.z }; }
static inline V3 operator*(V3 a, float s) { return { a.x * s, a.y * s, a.z * s }; }
static inline float dot(V3 a, V3 b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
static inline V3 cross(V3 a, V3 b) { return { a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x }; }
static inline float len(V3 a) { return sqrtf(dot(a, a)); }
static inline V3 unit(V3 a, V3 other) { const float l = len(a); return l > 1e-7f ? a * (1 / l) : other; }
static inline V3 mix(V3 a, V3 b, float t) { return a + (b - a) * t; }
static inline V3 at(const float* p) { return { p[0], p[1], p[2] }; }
static inline bool good(V3 a) { return isfinite(a.x) && isfinite(a.y) && isfinite(a.z) && dot(a, a) < 1e8f; }

// A place and a turn: p -> x * p.x + y * p.y + z * p.z + o. (Columns.)
struct Move {
	V3 x, y, z, o;
	V3 turn(V3 p) const { return x * p.x + y * p.y + z * p.z; }
	V3 back(V3 p) const { return { dot(x, p), dot(y, p), dot(z, p) }; }   // (of a turn without a size)
	V3 operator()(V3 p) const { return turn(p) + o; }
};
static inline Move operator*(const Move& a, const Move& b) { return { a.turn(b.x), a.turn(b.y), a.turn(b.z), a(b.o) }; }

struct Body {                // what there is to know each frame
	Move bone[BONES];        // BODY: how each bone of BONE[] has moved since rest
	Move world;              // BODY -> the world's axes; the place is not used
	V3 speed;                // his, in the world, m/s
	V3 push;                 // how it changes, m/s2
};

enum { N = PR * PC, CAPS = sizeof CAPSULES / sizeof *CAPSULES, SOLE = sizeof SOLES / sizeof *SOLES };
const float THICK = 0.012f;  // how far the sheet stays off his body

class Cloth {
	struct Link { short a, b; float rest, soft; };
	V3 p[N], v[N], was[N], air[N];
	V3 pin[N], pin0[N];              // where the held rows are to be: this frame, the one before
	V3 ca[CAPS], cb[CAPS], ca0[CAPS], cb0[CAPS];
	float lean[N][CAPS];             // how close to each capsule a point may come: no further off than at rest
	float drop[N];                   // the length of the sheet from the held edge to the point
	V3 nodes0[NR * NC][3];           // the turn of each bone's place at rest
	Link link[2400]; int links = 0, hard = 0;   // (the hard ones first: the sheet's own threads)
	bool ready = false, lies = false;
	float clock = 0, floor0 = 0;

	static int id(int r, int c) { return r * PC + c; }
	static V3 rest(int i) { return at(REST[i]); }
	void tie(int a, int b, float soft) {
		if (links < (int)(sizeof link / sizeof *link)) link[links++] = { (short)a, (short)b, len(rest(a) - rest(b)), soft };
	}
	static V3 nearest(V3 a, V3 b, V3 q) {
		const V3 d = b - a; const float l = dot(d, d);
		const float t = l > 1e-9f ? dot(q - a, d) / l : 0;
		return a + d * (t < 0 ? 0 : t > 1 ? 1 : t);
	}
	// Across, down and out of the sheet at a point, from its neighbours.
	template <class F> static void frame(F&& q, int r, int c, V3* out) {
		const int r0 = r > 0 ? r - 1 : 0, r1 = r < PR - 1 ? r + 1 : r, c0 = c > 0 ? c - 1 : 0, c1 = c < PC - 1 ? c + 1 : c;
		const V3 across = unit(q(id(r, c1)) - q(id(r, c0)), { 1, 0, 0 });
		V3 down = q(id(r1, c)) - q(id(r0, c));
		down = unit(down - across * dot(down, across), fabsf(across.z) < 0.9f ? V3{ 0, 0, -1 } : V3{ 0, 1, 0 });
		out[0] = across; out[1] = down; out[2] = cross(across, down);
	}
	static float noise(float t, float seat) {   // slow and never the same, -1 to 1
		return (sinf(t * 1.7f + seat * 2.1f) + sinf(t * 2.9f - seat * 3.7f + 1.3f) + sinf(t * 4.7f + seat * 5.3f + 4.1f)) * 0.3333f;
	}
	void prepare() {
		links = 0;
		// Every second link first, so that one does not undo the next.
		for (int odd = 0; odd < 2; odd++) {
			for (int r = odd; r < PR - 1; r += 2) for (int c = 0; c < PC; c++) tie(id(r, c), id(r + 1, c), 0);
			for (int r = 0; r < PR; r++) for (int c = odd; c < PC - 1; c += 2) tie(id(r, c), id(r, c + 1), 0);
		}
		hard = links;
		for (int r = 0; r < PR - 1; r++) for (int c = 0; c < PC - 1; c++) {
			tie(id(r, c), id(r + 1, c + 1), 3e-5f);
			tie(id(r, c + 1), id(r + 1, c), 3e-5f);
		}
		for (int r = 0; r < PR; r++) for (int c = 0; c < PC; c++) {   // against sharp folds
			if (r + 2 < PR) tie(id(r, c), id(r + 2, c), 1.2e-3f);
			if (c + 2 < PC) tie(id(r, c), id(r, c + 2), 1.2e-3f);
		}
		for (int i = 0; i < N; i++) {
			drop[i] = i < 2 * PC ? 0 : drop[i - PC] + len(rest(i) - rest(i - PC));
			for (int k = 0; k < CAPS; k++) {
				const float off = len(rest(i) - nearest(at(CAPSULES[k].a), at(CAPSULES[k].b), rest(i)));
				lean[i][k] = fminf(CAPSULES[k].r + THICK, off);
			}
		}
		for (int r = 0; r < NR; r++) for (int c = 0; c < NC; c++) frame([](int i) { return rest(i); }, r * 3, c * 2, nodes0[r * NC + c]);
		ready = true;
	}
	static V3 on_body(const Body& b, int i) {   // where a held point's place on his body is now: AIR
		V3 o = { 0, 0, 0 };
		for (int k = 0; k < 4; k++) if (HOLD[i].w[k] > 0) o = o + b.bone[HOLD[i].bone[k]](rest(i)) * HOLD[i].w[k];
		return b.world.turn(o);
	}
	// How far the upper rows may stray from his shoulders: row 0 and 1 not at all.
	static float leash(int r) { return r == 2 ? 0.040f : r == 3 ? 0.11f : 0.22f; }

public:
	float fastest = 0, longest = 0;   // for the tests

	void forget() { lies = false; }

	// One picture on. Gives how each bone of NODE[] has moved since rest: BODY.
	bool step(const Body& b, float dt, Move* out) {
		if (!ready) prepare();
		if (!(dt > 0.0005f)) dt = 0.0005f;
		if (dt > 0.1f) dt = 0.1f;
		float floor = 1e9f;
		for (int k = 0; k < SOLE; k++) floor = fminf(floor, b.world.turn(b.bone[SOLES[k].bone](at(SOLES[k].at))).z);
		for (int i = 0; i < HELD * PC; i++) { pin[i] = on_body(b, i); if (!good(pin[i])) { lies = false; return false; } }
		for (int k = 0; k < CAPS; k++) {
			ca[k] = b.world.turn(b.bone[CAPSULES[k].ba](at(CAPSULES[k].a)));
			cb[k] = b.world.turn(b.bone[CAPSULES[k].bb](at(CAPSULES[k].b)));
			if (!good(ca[k]) || !good(cb[k])) { lies = false; return false; }
		}
		if (!good(b.speed) || !good(b.push)) { lies = false; return false; }
		// The body turned or jumped further in one picture than any body does (a new place, a cut): start anew.
		if (lies) for (int c = 0; c < PC; c += PC - 1) if (len(pin[c] - pin0[c]) > 0.9f) lies = false;
		bool fresh = false;
		if (!lies) {
			for (int i = 0; i < N; i++) { p[i] = b.world.turn(b.bone[0](rest(i))); v[i] = { 0, 0, 0 }; }
			memcpy(pin0, pin, sizeof pin); memcpy(ca0, ca, sizeof ca); memcpy(cb0, cb, sizeof cb);
			floor0 = floor; lies = fresh = true;
		}
		const float all = fresh ? 0.6f : dt;   // (a new one hangs for a while first)
		int steps = (int)ceilf(all * 240.0f);
		if (steps < 1) steps = 1;
		const float h = all / steps, hh = h * h;
		const float fast = len(b.speed), most = 26.0f;
		const V3 wind0 = b.speed * -(fast > most ? most / fast : 1.0f);
		const float blow = fminf(fast, most);
		V3 push = b.push; const float pl = len(push);
		if (pl > 35) push = push * (35 / pl);
		const float tired = expf(-0.5f * h);
		for (int s = 0; s < steps; s++) {
			const float t = (s + 1.0f) / steps;
			clock += h;
			if (clock > 3600) clock -= 3600;
			// What the air does, by where the sheet faces it.
			for (int r = 0; r < PR; r++) for (int c = 0; c < PC; c++) {
				const int i = id(r, c);
				if (r < 2) continue;
				V3 f[3]; frame([&](int k) { return p[k]; }, r, c, f);
				const float gust = 0.55f + 0.10f * blow, seat = r * 0.33f + c * 0.21f, run = clock * (1.0f + 0.16f * blow);
				const V3 wind = wind0 + V3{ 0.5f + gust * noise(run, seat), 0.3f + gust * noise(run + 11, seat * 0.8f), 0.5f * gust * noise(run + 23, seat * 1.2f) };
				const V3 rel = wind - v[i];
				const float n = dot(rel, f[2]), face = 1 - expf(-0.85f * fabsf(n) * h), along = 1 - expf(-(0.10f + 0.035f * blow) * h);
				const V3 flat = rel - f[2] * n;
				air[i] = f[2] * (n * face) + flat * along;
			}
			for (int i = 2 * PC; i < N; i++) {
				v[i] = (v[i] + air[i] + (V3{ 0, 0, -9.81f } - push) * h) * tired;
				const float l = len(v[i]);
				if (l > 24) v[i] = v[i] * (24 / l);
				was[i] = p[i];
				p[i] = p[i] + v[i] * h;
			}
			for (int i = 0; i < 2 * PC; i++) { was[i] = p[i]; p[i] = mix(pin0[i], pin[i], t); }
			for (int round = 0; round < 4; round++) {
				for (int k = 0; k < (round & 1 ? links : hard); k++) {
					const Link& l = link[k];
					const float wa = l.a < 2 * PC ? 0.f : 1.f, wb = l.b < 2 * PC ? 0.f : 1.f;
					if (wa + wb == 0) continue;
					const V3 d = p[l.b] - p[l.a]; const float is = len(d);
					if (is < 1e-6f) continue;
					const V3 m = d * ((is - l.rest) / (is * (wa + wb + l.soft / hh)));
					p[l.a] = p[l.a] + m * wa; p[l.b] = p[l.b] - m * wb;
				}
			}
			for (int r = 2; r < HELD; r++) for (int c = 0; c < PC; c++) {
				const int i = id(r, c); const V3 home = mix(pin0[i], pin[i], t), d = p[i] - home; const float is = len(d), may = leash(r);
				if (is > may) p[i] = home + d * (may / is);
			}
			// It does not stretch: no point is further from the held edge than the sheet is long there.
			for (int i = 2 * PC; i < N; i++) {
				const V3 top = p[PC + i % PC], d = p[i] - top; const float is = len(d), may = drop[i] * 1.015f;
				if (is > may) p[i] = top + d * (may / is);
				const V3 e = p[i] - p[i - PC]; const float one = len(e), most1 = (drop[i] - drop[i - PC]) * 1.06f;   // nor does one piece
				if (one > most1 && i >= 2 * PC) p[i] = p[i - PC] + e * (most1 / one);
			}
			const float low = floor0 + (floor - floor0) * t + 0.015f;
			for (int k = 0; k < CAPS; k++) {
				const V3 a = mix(ca0[k], ca[k], t), e = mix(cb0[k], cb[k], t);
				const V3 mid = (a + e) * 0.5f; const float reach = len(e - a) * 0.5f + CAPSULES[k].r + THICK;
				for (int i = 2 * PC; i < N; i++) {
					const V3 m = p[i] - mid;
					if (dot(m, m) > reach * reach) continue;
					const V3 q = nearest(a, e, p[i]), d = p[i] - q; const float is = len(d), off = lean[i][k];
					if (is >= off || is < 1e-5f) continue;
					const V3 n = d * (1 / is); p[i] = q + n * off;
					const V3 slid = p[i] - was[i], flat = slid - n * dot(slid, n);   // and it rubs
					p[i] = p[i] - flat * 0.12f;
				}
			}
			for (int i = 2 * PC; i < N; i++) {
				if (p[i].z < low) { p[i].z = low; p[i].x += (was[i].x - p[i].x) * 0.4f; p[i].y += (was[i].y - p[i].y) * 0.4f; }
				v[i] = (p[i] - was[i]) * (1 / h);
			}
		}
		memcpy(pin0, pin, sizeof pin); memcpy(ca0, ca, sizeof ca); memcpy(cb0, cb, sizeof cb); floor0 = floor;
		fastest = longest = 0;
		for (int i = 0; i < N; i++) {
			if (!good(p[i])) { lies = false; return false; }
			if (i >= 2 * PC) fastest = fmaxf(fastest, len(v[i]));
			if (i >= PC) longest = fmaxf(longest, len(p[i] - p[i - PC]) / len(rest(i) - rest(i - PC)));
		}
		for (int r = 0; r < NR; r++) for (int c = 0; c < NC; c++) {
			const int n = r * NC + c, i = id(r * 3, c * 2);
			V3 f[3]; frame([&](int k) { return p[k]; }, r * 3, c * 2, f);
			for (V3& q : f) q = b.world.back(q);
			const V3* o = nodes0[n];
			auto col = [&](float x, float y, float z) { return f[0] * x + f[1] * y + f[2] * z; };
			Move m = { col(o[0].x, o[1].x, o[2].x), col(o[0].y, o[1].y, o[2].y), col(o[0].z, o[1].z, o[2].z), { 0, 0, 0 } };
			m.o = b.world.back(p[i]) - m.turn(rest(i));
			out[n] = m;
		}
		return true;
	}
};

}  // namespace cape
