// kara_e.asi: the body of our own hero "E", for kara_e.luau (that has the keys and the powers).
//
// The game's SET_PLAYER_MODEL does nothing: it writes the wish into a list that no code of this build reads (seen in the
// game's code at +451BDA0). So the hero is a person of his own: ViceHook makes him, the player gets him with the
// game's own way of going from one lead to the other, and the lead waits, hidden and frozen, until the hero goes.
//
// Hears  kara_e:hero, kara_e:me     what the script wants
// Says   kara_e_is                  "changing", "hero", "me" or "failed: <why>"
#include <windows.h>
#include <stdint.h>
#include <stdio.h>
#include <stdarg.h>
#include <initializer_list>
#include "pelerin_oyun.h"

static const uint64_t LOOK = 0xA2E268A460F517C3;   // the ped kara_e

struct Handle { uint64_t a, b; };
struct alignas(16) Vec { float x, y, z, w; };
static bool operator==(const Handle& l, const Handle& r) { return l.a == r.a && l.b == r.b; }
static bool some(const Handle& h) { return h.a || h.b; }

// What ViceHook lends (its docs: C++ reference). All of it is there from version 0.12 on.
typedef void (*Event)(const char* name, const char* json, void* ctx);
static void (*scriptRegister)(HMODULE, void (*)());
static void (*scriptUnregister)(HMODULE);
static void (*scriptWait)(DWORD);
static void (*nativeInit)(uint64_t);
static void (*nativePush64)(uint64_t);
static uint64_t* (*nativeCall)();
static BOOL (*spawnPed)(uint64_t, const Vec*, float, Handle*);   // (its Vector3 goes by address, as anything of 16 bytes does)
static int (*eventSubscribe)(HMODULE, const char*, Event, void*);
static BOOL (*eventEmit)(const char*, const char*);
static uint32_t (*holdGameSaves)(DWORD);
static int (*autosaveRunning)();
static void (*logLine)(const char*);
// For the cape alone: without them it follows his body.
static cape::HookInstall hookInstall;
static cape::HookRemove hookRemove;
static uintptr_t (*getGameBase)();

// The game's natives, by the numbers in ViceLuau's list; denetim/komutlar.py holds them against that list and the game.
enum : uint64_t {
	PLAYER_PED_ID = 0x6471F11FF69D8A77, GET_PLAYER_INDEX = 0x26A8372BB81C7A4F, CHANGE_PLAYER_PED = 0x0AB768C90340657C,
	DOES_ENTITY_EXIST = 0xD1F0E9882BD42914, IS_ENTITY_DEAD = 0x18AFB44582A4E077, GET_ENTITY_COORDS = 0x6C660BB25792A0F9,
	SET_ENTITY_COORDS = 0xF9F5FD94F97BC258, GET_ENTITY_HEADING = 0x91D0AAF83DCF226A, SET_ENTITY_HEADING = 0xBA3B9AE430D463F9,
	SET_ENTITY_VISIBLE = 0x37B27ED0E86B4B03, SET_ENTITY_COLLISION = 0xF6BAC47309907DF6, FREEZE_ENTITY_POSITION = 0x294E68AB82610485,
	SET_ENTITY_INVINCIBLE = 0x3BD903475A3C78C9, SET_ENTITY_AS_MISSION_ENTITY = 0xF7D1A79123E63D77,
	IS_PED_IN_ANY_VEHICLE = 0xE2DA35F466854298, DELETE_PED = 0x066C9A3A33F10EBF, IS_MODEL_VALID = 0xF848F103C6D37271,
	REQUEST_MODEL = 0x9DB903CF05D701C5, HAS_MODEL_LOADED = 0x622A2E49ED7C4747, SET_MODEL_AS_NO_LONGER_NEEDED = 0xD742B065B5269106,
	GET_MISSION_FLAG = 0xDDDB538E4C474272,   // (nameless in the list; it reads the byte that SET_MISSION_FLAG writes: +3E86CF0)
};

struct Call {
	explicit Call(uint64_t id) { nativeInit(id); }
	Call& u(uint64_t v) { nativePush64(v); return *this; }
	Call& f(float v) { uint32_t w; memcpy(&w, &v, 4); return u(w); }
	Call& h(const Handle& v) { return u(v.a).u(v.b); }
	Call& v(const Vec& p) { uint64_t w[2]; memcpy(w, &p, 16); return u(w[0]).u(w[1] & 0xFFFFFFFF); }
	uint64_t* go() { return nativeCall(); }
	bool yes() { return (uint32_t)*nativeCall() != 0; }
	float number() { float v; memcpy(&v, nativeCall(), 4); return v; }
	Handle handle() { Handle v; memcpy(&v, nativeCall(), 16); return v; }
	Vec place() { Vec v; memcpy(&v, nativeCall(), 16); v.w = 0; return v; }
};

static void say(const char* form, ...) {
	char t[300]; va_list a; va_start(a, form); vsnprintf(t, sizeof t, form, a); va_end(a);
	char l[320]; snprintf(l, sizeof l, "kara_e: body: %s", t); logLine(l);
}
static void tell(const char* what) { char j[200]; snprintf(j, sizeof j, "\"%s\"", what); eventEmit("kara_e_is", j); }

static Handle player() { return Call(PLAYER_PED_ID).handle(); }
static bool there(const Handle& h) { return some(h) && Call(DOES_ENTITY_EXIST).h(h).yes(); }

// (A person's place is read at the middle of the body and written at the feet: the game takes the model's own depth off,
// at +5C30574. The flags are the ones the game's teleports take.)
static void place(const Handle& h, Vec at, float way, float up) {
	at.z += up - 0.95f;
	Call(SET_ENTITY_COORDS).h(h).v(at).u(0).u(1).u(1).u(0).f(-1.0f).go();
	Call(SET_ENTITY_HEADING).h(h).f(way).go();
}

// Keeps the lead out of the world while the hero is about, and gives them back.
static void put_away(const Handle& h, bool away) {
	Call(SET_ENTITY_VISIBLE).h(h).u(!away).go();
	Call(SET_ENTITY_COLLISION).h(h).u(!away).u(!away).u(0).go();
	Call(FREEZE_ENTITY_POSITION).h(h).u(away).go();
	Call(SET_ENTITY_INVINCIBLE).h(h).u(away).go();
}

// Both are written down in the program's own environment too: a plugin that is loaded again finds them there.
static void remember(const char* name, const Handle& h) {
	char t[40]; snprintf(t, sizeof t, "%016llX%016llX", (unsigned long long)h.a, (unsigned long long)h.b);
	SetEnvironmentVariableA(name, some(h) ? t : nullptr);
}
static Handle recall(const char* name) {
	char t[40]; unsigned long long a = 0, b = 0;
	if (GetEnvironmentVariableA(name, t, sizeof t) != 32 || sscanf_s(t, "%16llX%16llX", &a, &b) != 2) return {};
	return { a, b };
}

enum Want { ME, HERO };
static volatile Want want = ME;
static Handle lead = {}, hero = {};   // while the hero is there: who waits, and who he is
static HMODULE self;

// Waits, and keeps the game's saves waiting meanwhile: none may be written with somebody else as the player.
static void hold() { holdGameSaves(1000); scriptWait(0); }

static bool give_player(const Handle& to) {
	const uint64_t index = (uint32_t)*Call(GET_PLAYER_INDEX).go();
	Call(CHANGE_PLAYER_PED).u(index).h(to).u(0).u(1).u(0).go();   // (as the game's own scripts go from one lead to the other)
	const ULONGLONG until = GetTickCount64() + 2000;
	while (!(player() == to)) {
		if (GetTickCount64() > until) return false;
		hold();
	}
	return true;
}

static bool has_cape;
// The cape hangs on him: its own cloth, worked out while the game draws (pelerin_oyun.h).
static void wear_cape(bool sits) {
	static const char* const WHY[] = { "", "no bones", "its bones are not there", "a bone of his is not there", "his bones rest elsewhere", "a skeleton that reads strangely", "bones left out", "a strange place", "the cloth gave up", "a fault" };
	static LONG said = -1, count = 0; static int told = 0;
	cape::follow(&hero, sits);
	const LONG why = cape::trouble;
	if (why != said) {
		if (why) say("cape: %s (%ld): it follows his body", WHY[why < (LONG)_countof(WHY) ? why : 0], why);
		said = why;
	}
	// (What is passing may pass: a few more tries, seconds apart.)
	if (why && told < 5 && ++count > 120) { told++; count = 0; cape::trouble = 0; }
	static bool first = true;
	if (first && cape::worked >= 300) { first = false; say("cape: a cloth of its own, %ld us at most in %ld pictures", cape::longest, cape::worked); }
}

static void forget_hero() {
	if (has_cape) cape::leave();
	if (there(hero) && !(player() == hero)) {
		alignas(16) Handle h = hero;
		Call(DELETE_PED).u((uint64_t)&h).go();
	}
	Call(SET_MODEL_AS_NO_LONGER_NEEDED).u(LOOK).go();
	lead = hero = {};
	remember("KARA_E_LEAD", lead); remember("KARA_E_HERO", hero);
}

static const char* not_now(const Handle& me) {
	if (!there(me) || !(player() == me)) return "no player";
	if (Call(IS_ENTITY_DEAD).h(me).yes()) return "dead";
	if (Call(IS_PED_IN_ANY_VEHICLE).h(me).u(0).u(0).u(0).yes()) return "in a vehicle";
	return nullptr;
}

static const char* become_hero() {
	const Handle me = player();
	if (const char* why = not_now(me)) return why;
	if (!Call(IS_MODEL_VALID).u(LOOK).yes()) return "the ped kara_e is not in the game";
	const ULONGLONG began = GetTickCount64();
	while (autosaveRunning() == 1) {
		if (GetTickCount64() > began + 15000) return "the game is saving";
		scriptWait(0);
	}
	Call(REQUEST_MODEL).u(LOOK).u(0).go();
	while (!Call(HAS_MODEL_LOADED).u(LOOK).yes()) {
		if (GetTickCount64() > began + 30000) return "the model did not load";
		hold();
	}
	const Vec at = Call(GET_ENTITY_COORDS).h(me).u(0).place();
	const float way = Call(GET_ENTITY_HEADING).h(me).number();
	Vec above = at; above.z += 1.0f;
	Handle made = {};
	const BOOL done = spawnPed(LOOK, &above, way, &made);
	say("made %d in %llu ms: %016llX%016llX", done, GetTickCount64() - began, (unsigned long long)made.a, (unsigned long long)made.b);
	if (!there(made)) return "the game did not make him";
	hero = made; lead = me;
	if (const char* why = not_now(me)) {   // (he got into a car while the hero was being made)
		forget_hero();
		return why;
	}
	Call(SET_ENTITY_VISIBLE).h(hero).u(1).go();
	Call(SET_ENTITY_AS_MISSION_ENTITY).h(hero).u(1).u(1).go();
	Call(SET_ENTITY_AS_MISSION_ENTITY).h(lead).u(1).u(1).go();
	if (!give_player(hero)) {
		forget_hero();
		return "the player did not go over to him";
	}
	remember("KARA_E_LEAD", lead); remember("KARA_E_HERO", hero);
	put_away(lead, true);
	place(hero, at, way, 0.0f);
	return nullptr;
}

static const char* become_me() {
	if (!there(lead)) return "the lead is gone: load a save";
	const Vec at = Call(GET_ENTITY_COORDS).h(hero).u(0).place();
	const float way = Call(GET_ENTITY_HEADING).h(hero).number();
	const bool driving = Call(IS_PED_IN_ANY_VEHICLE).h(hero).u(0).u(0).u(0).yes();
	place(lead, at, way, driving ? 2.5f : 0.0f);
	put_away(lead, false);
	if (!give_player(lead)) {
		put_away(lead, true);
		return "the player did not go back";
	}
	forget_hero();
	return nullptr;
}

static void on_event(const char* name, const char*, void*) {
	want = !strcmp(name, "kara_e:hero") ? HERO : ME;
}

static void script() {
	// (Never ViceHook's mission_started: whoever hears that makes it search the scripts' memory every few seconds, and the
	// game stands still for 0.2-0.3 s each time.)
	for (const char* name : { "kara_e:hero", "kara_e:me" }) {
		if (!eventSubscribe(self, name, on_event, nullptr)) say("no events of the name %s", name);
	}
	hero = recall("KARA_E_HERO"); lead = recall("KARA_E_LEAD");
	if (some(hero)) say("loaded again while the hero was there: back to the lead");
	const char* none = cape::start(self, getGameBase ? (uint8_t*)getGameBase() : nullptr, hookInstall, hookRemove);
	has_cape = !none;
	say(none ? "ready; the cape follows his body: %s" : "ready; the cape is a cloth of its own", none);
	ULONGLONG apart = 0, again = 0;
	bool mission = true;            // was one running on the last frame (only its beginning counts)
	const char* before = nullptr;   // why it went wrong the last time: said once
	for (;;) {
		const bool is = some(hero);
		const ULONGLONG now = GetTickCount64();
		if (!is) mission = true;
		if (is) {
			holdGameSaves(1000);
			const bool runs = Call(GET_MISSION_FLAG).yes();   // a mission that begins needs its lead
			if (runs && !mission && want == HERO) { say("a mission begins"); want = ME; }
			mission = runs;
			if (has_cape && there(hero)) wear_cape(Call(IS_PED_IN_ANY_VEHICLE).h(hero).u(0).u(0).u(0).yes());
			// The game gave the player to somebody else (a mission, the other lead, a game loaded): it knows best.
			const Handle who = player();
			if (who == hero || !some(who)) apart = 0;
			else if (!apart) apart = now;
			else if (now > apart + 500) {
				say("the game changed the player itself");
				if (there(lead)) put_away(lead, false);
				forget_hero();
				apart = 0; want = ME;
				tell("me");
				continue;
			}
		}
		if (is != (want == HERO) && now >= again && !apart) {
			if (!before) tell("changing");
			for (int i = 0; i < 3; i++) hold();   // (what is told arrives with the next frame)
			const char* wrong = is ? become_me() : become_hero();
			if (!wrong) {
				before = nullptr;
				say(is ? "the lead again" : "the hero");
				tell(is ? "me" : "hero");
			} else {
				char t[160]; snprintf(t, sizeof t, "failed: %s", wrong);
				if (wrong != before) { say("%s", t); tell(t); }
				before = is ? wrong : nullptr;
				if (is) again = now + 5000; else want = ME;
			}
		}
		scriptWait(0);
	}
}

BOOL APIENTRY DllMain(HMODULE module, DWORD why, LPVOID) {
	if (why == DLL_PROCESS_ATTACH) {
		self = module;
		const HMODULE v = GetModuleHandleA("ViceHook.dll");
		if (!v) return TRUE;
#define TAKE(n) if (!((*(FARPROC*)&n) = GetProcAddress(v, #n))) { if (logLine) logLine("kara_e: body: this ViceHook has no " #n); return TRUE; }
		TAKE(logLine) TAKE(scriptUnregister) TAKE(scriptWait) TAKE(nativeInit) TAKE(nativePush64) TAKE(nativeCall) TAKE(spawnPed)
		TAKE(eventSubscribe) TAKE(eventEmit) TAKE(holdGameSaves) TAKE(autosaveRunning) TAKE(scriptRegister)
		(FARPROC&)hookInstall = GetProcAddress(v, "hookInstall"); (FARPROC&)hookRemove = GetProcAddress(v, "hookRemove"); (FARPROC&)getGameBase = GetProcAddress(v, "getGameBase");
		scriptRegister(module, script);
	} else if (why == DLL_PROCESS_DETACH && scriptUnregister) {
		cape::stop(hookRemove);
		scriptUnregister(module);
	}
	return TRUE;
}
