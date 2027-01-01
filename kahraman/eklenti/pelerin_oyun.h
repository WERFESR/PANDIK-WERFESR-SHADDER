// The cape in the game. The game keeps his bones, moves them, and at the very end writes one table for the picture: how
// far each bone of the drawn model has moved since rest (+534DBA0). Nothing of the game is changed: once that table is
// written, the rows of the 42 bones the cape hangs on are written again, with what the cloth does (pelerin.h).
// These bones move nothing else of his. If anything here is not as expected the rows stay the game's, and the cape
// follows his body.
#pragma once
#include <windows.h>
#include <stdint.h>
#include <xmmintrin.h>
#include <initializer_list>
#include "pelerin.h"

namespace cape {

typedef int (*HookInstall)(HMODULE, void* target, void* detour, void** original, const void* expected, int size);
typedef BOOL (*HookRemove)(int);

enum { WRITER = 0x534DBA0, WRAPPER = 0x534D620, ENTITY = 0xC51680 };   // build 1.0.2.1
static const uint8_t WRITER_IS[] = { 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0xD8, 0, 0, 0, 0xC5, 0x78, 0x29, 0x94, 0x24, 0xC0, 0, 0, 0 };
static const uint8_t WRAPPER_IS[] = { 0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0x10, 0x01, 0, 0, 0xC5, 0x78, 0x29, 0xBC, 0x24, 0, 0x01, 0, 0 };
static const uint8_t ENTITY_IS[] = { 0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x46, 0x5C, 0x7E, 0xFF, 0x48, 0x85, 0xC0, 0x74, 0x1E };
const float SECTOR = 32.0f;   // (the game's own, at +615A290)

struct Table { void* rows; uint32_t count, handle; };
typedef void (*Writer)(uint8_t* skeleton, float* rows, uint32_t count, const uint16_t* bones);
typedef void (*Wrapper)(Table* out, uint8_t* skeleton, const uint16_t* bones, uint32_t count, uint8_t doubled);
static Writer writer;
static Wrapper wrapper;
static int hooks[2];
static uint8_t* (*entity_of)(const void* handle);

// From the script: whose cape, which picture, and whether he sits in something (no wind there).
static uint8_t* volatile mine;
static volatile LONG picture;
static volatile bool inside;
// To the script, that says it in the log: why the cape only follows him (0: it does not).
static volatile LONG trouble;
static volatile LONG worked;     // pictures the cloth was worked out for
static volatile LONG longest;    // the longest it took, in microseconds

static SRWLOCK door = SRWLOCK_INIT;
static Cloth cloth;
static Body body;
static Move nodes[NR * NC];
static bool have;                // nodes[] holds something
static LONG seen;                // the picture it is of
static LONGLONG when, ticks;
static uint8_t* known;           // the part of the skeleton the numbers below are for
static int16_t bone_at[BONES], node_of[1024];
static V3 last_at; static int16_t last_sector[2]; static bool moving;

static Move pose(const float* s) {   // a turn x y z w, a place, a size
	const float x = s[0], y = s[1], z = s[2], w = s[3];
	return { V3{ 1 - 2 * (y * y + z * z), 2 * (x * y + z * w), 2 * (x * z - y * w) } * s[8],
		V3{ 2 * (x * y - z * w), 1 - 2 * (x * x + z * z), 2 * (y * z + x * w) } * s[9],
		V3{ 2 * (x * z + y * w), 2 * (y * z - x * w), 1 - 2 * (x * x + y * y) } * s[10], { s[4], s[5], s[6] } };
}
static Move rows4(const float* m) { return { at(m), at(m + 4), at(m + 8), at(m + 12) }; }

// His skeleton must be the one the cape was made for: every bone there, and at rest where it was.
static int learn(uint8_t* part) {
	const int count = *(uint16_t*)(part + 0x6C);
	const uint8_t* records = *(uint8_t**)(part + 0x28); const float* inverse = *(float**)(part + 0x30);
	if (count < 64 || count > 1024 || !records || !inverse) return 1;
	for (int16_t& b : bone_at) b = -1;
	for (int16_t& n : node_of) n = -1;
	int nodes_found = 0;
	for (int i = 0; i < count; i++) {
		const uint32_t name = *(const uint32_t*)(records + i * 0x50 + 0x1C);
		for (int k = 0; k < BONES; k++) if (BONE[k] == name) bone_at[k] = (int16_t)i;
		for (int k = 0; k < NR * NC; k++) if (NODE[k] == name) { node_of[i] = (int16_t)k; nodes_found++; }
	}
	if (nodes_found != NR * NC) return 2;
	for (int k = 0; k < BONES; k++) {
		if (bone_at[k] < 0) return 3;
		const Move m = rows4(inverse + bone_at[k] * 16);
		const V3 off = m.back(m.o) * -1.0f - at(BIND_AT[k]);
		if (!(dot(off, off) < 0.02f * 0.02f)) return 4;
	}
	known = part;
	return 0;
}

static int work(uint8_t* skeleton) {
	if (*(int*)(skeleton + 0x14) < 1) return 5;
	uint8_t* part = *(uint8_t**)(skeleton + 0x18);
	if (!part) return 5;
	if (part != known) { const int why = learn(part); if (why) return why; }
	const uint8_t* p = *(uint8_t**)skeleton; const float* world = *(float**)(skeleton + 8);
	const int total = *(int*)(skeleton + 0x1D4), slots = *(int*)(skeleton + 0x1D8);
	if (!p || !world || total < 1 || total > 4096 || slots < 1 || slots > total) return 5;
	const float* inverse = *(float**)(part + 0x30); const int16_t* parents = *(int16_t**)(part + 0x40);
	const uint8_t* poses = p + slots * 48 + 0x30; const int16_t* slot_of = (const int16_t*)(p + slots * 96 + 0x30);
	if (!parents) return 5;
	for (int k = 0; k < BONES; k++) {
		int b = bone_at[k];
		for (int up = 0; b >= 0 && slot_of[b] < 0 && up < 64; up++) b = parents[b];   // (small bones are left out from afar)
		if (b < 0 || slot_of[b] < 0 || slot_of[b] >= slots) return 6;
		body.bone[k] = pose((const float*)(poses + slot_of[b] * 48)) * rows4(inverse + b * 16);
	}
	body.world = rows4(world);
	for (V3* a : { &body.world.x, &body.world.y, &body.world.z }) { const float l = len(*a); if (!(l > 0.3f && l < 3)) return 7; *a = *a * (1 / l); }
	LARGE_INTEGER now; QueryPerformanceCounter(&now);
	if (!ticks) { LARGE_INTEGER f; QueryPerformanceFrequency(&f); ticks = f.QuadPart; }
	const float dt = when ? (float)((double)(now.QuadPart - when) / ticks) : 1.0f;
	when = now.QuadPart;
	if (dt > 1.0f) { cloth.forget(); moving = false; }   // (he was away, or the game stood)
	// His speed, from where he was the last time; evened out, as pictures do not come evenly.
	int16_t sector[2]; memcpy(sector, world + 15, 4);
	const V3 here = at(world + 12);
	V3 gone = here - last_at;
	gone.x += (sector[0] - last_sector[0]) * SECTOR; gone.y += (sector[1] - last_sector[1]) * SECTOR;
	last_at = here; memcpy(last_sector, sector, 4);
	const V3 raw = gone * (1 / fmaxf(dt, 0.001f));
	const V3 before = body.speed;
	if (inside || !good(raw)) body.speed = body.push = { 0, 0, 0 };
	else if (!moving) { body.speed = body.push = { 0, 0, 0 }; }
	else if (dot(raw, raw) > 400.0f * 400.0f) body.push = { 0, 0, 0 };   // (put somewhere else)
	else {
		body.speed = mix(before, raw, 1 - expf(-dt / 0.05f));
		body.push = (body.speed - before) * (1 / fmaxf(dt, 0.001f));
	}
	moving = true;
	if (!cloth.step(body, dt, nodes)) return 8;
	QueryPerformanceCounter(&now);
	const LONG us = (LONG)((now.QuadPart - when) * 1000000 / ticks);
	if (us > longest) longest = us;
	worked = worked + 1;
	return 0;
}

static void put(float* row, const Move& m, bool doubled) {
	__m128 a, b, c;
	if (!doubled) {
		a = _mm_setr_ps(m.x.x, m.y.x, m.z.x, m.o.x); b = _mm_setr_ps(m.x.y, m.y.y, m.z.y, m.o.y); c = _mm_setr_ps(m.x.z, m.y.z, m.z.z, m.o.z);
	} else {                     // a turn, half the place times it, and a size
		float q[4]; const float t = m.x.x + m.y.y + m.z.z;
		if (t > 0) { const float s = sqrtf(t + 1) * 2; q[3] = s / 4; q[0] = (m.y.z - m.z.y) / s; q[1] = (m.z.x - m.x.z) / s; q[2] = (m.x.y - m.y.x) / s; }
		else if (m.x.x > m.y.y && m.x.x > m.z.z) { const float s = sqrtf(1 + m.x.x - m.y.y - m.z.z) * 2; q[3] = (m.y.z - m.z.y) / s; q[0] = s / 4; q[1] = (m.y.x + m.x.y) / s; q[2] = (m.z.x + m.x.z) / s; }
		else if (m.y.y > m.z.z) { const float s = sqrtf(1 + m.y.y - m.x.x - m.z.z) * 2; q[3] = (m.z.x - m.x.z) / s; q[0] = (m.y.x + m.x.y) / s; q[1] = s / 4; q[2] = (m.z.y + m.y.z) / s; }
		else { const float s = sqrtf(1 + m.z.z - m.x.x - m.y.y) * 2; q[3] = (m.x.y - m.y.x) / s; q[0] = (m.z.x + m.x.z) / s; q[1] = (m.z.y + m.y.z) / s; q[2] = s / 4; }
		const V3 o = m.o * 0.5f;
		a = _mm_loadu_ps(q);
		b = _mm_setr_ps(o.x * q[3] + o.y * q[2] - o.z * q[1], o.y * q[3] + o.z * q[0] - o.x * q[2], o.z * q[3] + o.x * q[1] - o.y * q[0], -(o.x * q[0] + o.y * q[1] + o.z * q[2]));
		c = _mm_setr_ps(1, 1, 1, 0);
	}
	_mm_storeu_ps(row, a); _mm_storeu_ps(row + 4, b); _mm_storeu_ps(row + 8, c);
}

// The rows lie in memory for the card: written in order, never read.
static void dress(uint8_t* skeleton, float* rows, uint32_t count, const uint16_t* bones, bool doubled) {
	if (!rows || !bones || count > 1024) return;
	AcquireSRWLockExclusive(&door);
	__try {
		const LONG now = picture;
		if (!trouble && now != seen) {
			seen = now;
			const int why = work(skeleton);
			have = !why;
			if (why) { cloth.forget(); moving = false; trouble = why; }
		}
		if (have && !trouble) {
			for (uint32_t i = 0; i < count; i++) if (bones[i] < 1024 && node_of[bones[i]] >= 0) put(rows + i * 12, nodes[node_of[bones[i]]], doubled);
			_mm_sfence();
		}
	} __except (EXCEPTION_EXECUTE_HANDLER) {
		have = false; trouble = 9;
	}
	ReleaseSRWLockExclusive(&door);
}
static void on_writer(uint8_t* skeleton, float* rows, uint32_t count, const uint16_t* bones) {
	writer(skeleton, rows, count, bones);
	if (skeleton && skeleton == mine) dress(skeleton, rows, count, bones, false);
}
static void on_wrapper(Table* out, uint8_t* skeleton, const uint16_t* bones, uint32_t count, uint8_t doubled) {
	wrapper(out, skeleton, bones, count, doubled);   // (without "doubled" it ends in the writer)
	if (doubled && skeleton && skeleton == mine) dress(skeleton, (float*)out->rows, out->count < count ? out->count : count, bones, true);
}

static bool same(const uint8_t* a, const void* b, size_t n) {
	__try { return !memcmp(a, b, n); } __except (EXCEPTION_EXECUTE_HANDLER) { return false; }
}
static const char* start(HMODULE self, uint8_t* game, HookInstall install, HookRemove remove) {
	if (!game || !install || !remove) return "this ViceHook lends no hooks";
	if (!same(game + WRITER, WRITER_IS, sizeof WRITER_IS) || !same(game + WRAPPER, WRAPPER_IS, sizeof WRAPPER_IS) || !same(game + ENTITY, ENTITY_IS, sizeof ENTITY_IS)) return "another build of the game";
	entity_of = (uint8_t* (*)(const void*))(game + ENTITY);
	hooks[0] = install(self, game + WRITER, (void*)on_writer, (void**)&writer, WRITER_IS, sizeof WRITER_IS);
	if (hooks[0] <= 0) { hooks[0] = 0; return "the table's writer could not be followed"; }
	hooks[1] = install(self, game + WRAPPER, (void*)on_wrapper, (void**)&wrapper, WRAPPER_IS, sizeof WRAPPER_IS);
	if (hooks[1] <= 0) { hooks[1] = 0; remove(hooks[0]); hooks[0] = 0; return "the table's second writer could not be followed"; }
	return nullptr;
}
static void stop(HookRemove remove) {
	mine = nullptr;
	for (int& h : hooks) if (h && remove) { remove(h); h = 0; }
}
// Each frame while he is there, on the script's thread. (Anybody else's table is left alone.)
static void follow(const void* handle, bool sits) {
	uint8_t* s = nullptr;
	__try {
		uint8_t* e = entity_of(handle);
		if (e) s = (*(uint8_t* (***)(void*))e)[0xA8 / 8](e);
	} __except (EXCEPTION_EXECUTE_HANDLER) { s = nullptr; }
	inside = sits; mine = s;
	InterlockedIncrement(&picture);
}
static void leave() {   // he goes
	mine = nullptr;
	AcquireSRWLockExclusive(&door);
	cloth.forget(); have = moving = false; known = nullptr; when = 0; trouble = 0; worked = longest = 0;
	ReleaseSRWLockExclusive(&door);
}

}  // namespace cape
