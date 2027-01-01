-- kara_e.luau: our own hero "E" (black suit, black cape). Part of the PANDİK package, off until you switch it on.
--
--   N       hero on / off (nothing at all is touched while off): the look and the powers.
--           The body is kara_e.asi's work; without it, or without the ped, there are only the powers.
--   T       flight on / off.  W A S D: where you look, SHIFT: fast, SPACE: up, CTRL: down
--   ALT+W   super speed on the ground
--   Z       eye beam (hold)          Y   freezing breath (hold)
--   O       see people through walls on / off
--   Mouse 1 pressed shortly: a blow that throws people and cars
--           held: he takes who stands before him by the neck and holds them; the cross shows where they will fly.
--           Mouse 2 meanwhile: how hard (the ring goes up and down, let go where you want it). Letting go of Mouse 1 throws.
--           (With a gun in the hand and Mouse 2 pressed first the mouse is the game's: aiming and shooting.)
--
-- The hero cannot be hurt, from the moment he is there until he stands on the ground again as the lead.
-- Everything the hero changed is put back when it is switched off, when the ped changes and when the script goes.
local CONFIG = {
	fly_speed = 45, fly_fast = 160, fly_turn = 5,   -- metres a second, and how quickly the speed follows
	fly_lean = 1.15,                                -- how far he lies forward at full speed (radians; 0: upright)
	run_speed = 40,
	beam_reach = 250, beam_every = 0.35, beam_damage = 1.0,
	blow_reach = 4.5, blow_force = 60, blow_lift = 14, blow_speed = 22,
	hold_after = 0.25, grab_reach = 4.5,            -- seconds Mouse 1 is down before it is no blow any more; metres
	throw_slow = 10, throw_fast = 90,               -- metres a second at no power and at all of it
	power_time = 1.1,                               -- seconds from no power to all of it
	breath_reach = 14, frozen_for = 8,
	xray_reach = 60,
	look = true,                                    -- false: the powers only, you stay who you are
	slam_speed = 35,                                -- falling faster than this onto the ground shakes it
}
local KEY = { hero = 0x4E, fly = 0x54, beam = 0x5A, breath = 0x59, xray = 0x4F, w = 0x57, a = 0x41, s = 0x53, d = 0x44,
	shift = 0x10, space = 0x20, ctrl = 0x11, alt = 0x12, blow = 0x01, aim = 0x02 }

local N = vise.native.call
local ZERO = string.rep("\0", 16)
-- The bones, by the number the game gives a bone's name, and places in the head's own axes (up, forward, right), measured
-- on the hero's model: the eyes, the mouth, the middle of the head.
local HEAD, NECK, CHEST = 0x34C53E77, 0x5F057D66, 0x2B3FA955
local EYE_UP, EYE_ON, EYE_SIDE = 0.0551, 0.0829, 0.0326
-- What the game itself does on Mouse 1 without a gun (INPUT_ATTACK, and the block of INPUT_MELEE_... in its list of
-- controls): the punches, the grip and the choking. All of it is off while the hero's own hands are on the mouse.
local ATTACK, AIM, PUNCH = 0x07CE1E61, 0xF84FA74F, 0xB2F377E8
local GAMES_HANDS = { 0x215BD5F2, 0x72C288E6, 0xD5D78128, 0x80C76958, 0xC64F875D, 0xB5EEEFB7, 0xEF3A81B7, 0x2277FAE9, 0xDC348A49,
	0x931F4D4D, 0x8440EEED, 0xADEAF48C, 0x4D437B2C }
local function log(s) vise.log("kara_e: " .. s) end

-- A native that fails is said once, and the rest goes on.
local said = {}
local function try(name, sig, ...)
	local r = table.pack(pcall(N, name, sig, ...))
	if not r[1] then
		if not said[name] then
			said[name] = true
			log(name .. " failed: " .. tostring(r[2]))
		end
		return nil
	end
	return table.unpack(r, 2, r.n)
end
local function yes(v) return v == true or (type(v) == "number" and v ~= 0) end
local function valid(h) return type(h) == "string" and h ~= ZERO and vise.native.handle_valid(h) end

local down, was = {}, {}
local function keys()
	for name, code in KEY do
		was[name] = down[name]
		local ok, d = pcall(vise.input.is_key_down, code)
		down[name] = ok and d == true
	end
end
local function hit(name) return down[name] and not was[name] end

local me, on, flying, xray = nil, false, false, false
local clock, vx, vy, vz = 0, 0, 0, 0
local beam_at, fall = 0, 0
local frozen, people = {}, {}
local note, note_until = "", 0
local high, climb = nil, 0                 -- how high the player was on the last tick, and metres a second up since then
local rays, marks, cross, glows, puffs = {}, {}, nil, {}, {}   -- what the picture is drawn from, made on the tick
local lead = nil                           -- who waits, hidden, while the hero is there: never touched by a power
local soft = false                         -- switched off in the air: he stays safe until he has landed
local cam = nil                            -- where the camera is and how it sees, this tick
local hand = { at = nil, man = nil, power = 0.5, up = 1, tries = 0 }
local punch_until, alive_at = 0, 0
local thrown = {}
local lean, lean_bad, lean_was = 0, 0, nil

local function say(s) note, note_until = s, clock + 3 end

local function where(h)
	local x, y, z = try("ENTITY::GET_ENTITY_COORDS", "h,b->v3", h, true)
	if type(x) == "number" and type(y) == "number" and type(z) == "number" then return x, y, z end
	return nil
end

-- The way the camera looks, and its yaw. (Angles are radians in this game, here and in its headings: the game's own code
-- was run on known directions, denetim/aci.py.)
local function look()
	local px, _, yaw = try("CAM::GET_GAMEPLAY_CAM_ROT", "i32->v3", 2)
	if type(px) ~= "number" or type(yaw) ~= "number" then return nil end
	return -math.sin(yaw) * math.cos(px), math.cos(yaw) * math.cos(px), math.sin(px), yaw
end

local b_hit, b_at, b_n, b_e = buffer.create(8), buffer.create(32), buffer.create(32), buffer.create(32)
-- What a line from one point along a direction meets first: where, and whom (nil: the map).
local SOLID = 1 + 2 + 4 + 8 + 16
local function ray(x, y, z, dx, dy, dz, reach)
	local tx, ty, tz = x + dx * reach, y + dy * reach, z + dz * reach
	local id = try("SHAPETEST::START_EXPENSIVE_SYNCHRONOUS_SHAPE_TEST_LOS_PROBE", "v3,v3,u32,h,u32->i32", x, y, z, tx, ty, tz, SOLID, me, 0)
	if type(id) ~= "number" or id == 0 then return tx, ty, tz, nil, false end
	buffer.fill(b_hit, 0, 0) buffer.fill(b_at, 0, 0) buffer.fill(b_e, 0, 0)
	local st = try("SHAPETEST::GET_SHAPE_TEST_RESULT", "i32,buf,buf,buf,buf,b->u32", id, b_hit, b_at, b_n, b_e, false)
	if st ~= 2 or buffer.readi32(b_hit, 0) == 0 then return tx, ty, tz, nil, false end
	local h = buffer.readstring(b_e, 0, 16)
	if not valid(h) or h == me or not yes(try("ENTITY::DOES_ENTITY_EXIST", "h->b", h)) then h = nil end
	return buffer.readf32(b_at, 0), buffer.readf32(b_at, 4), buffer.readf32(b_at, 8), h, true
end

local function is_ped(h) return yes(try("ENTITY::IS_ENTITY_A_PED", "h->b", h)) end
local function push(h, x, y, z)
	try("ENTITY::APPLY_FORCE_TO_ENTITY", "h,i32,v3,v3,i32,b,b,b,b,b->", h, 1, x, y, z, 0.0, 0.0, 0.0, 0, false, true, true, false, true)
end

-- Where a point of the world is on the screen, 0 to 1 each way.
local s_x, s_y = buffer.create(8), buffer.create(8)
local function on_screen(x, y, z)
	if not yes(try("GRAPHICS::GET_SCREEN_COORD_FROM_WORLD_COORD", "v3,buf,buf->b", x, y, z, s_x, s_y)) then return nil end
	return buffer.readf32(s_x, 0), buffer.readf32(s_y, 0)
end

local function thaw(all)
	for h, at in frozen do
		if all or clock >= at then
			frozen[h] = nil
			if valid(h) and yes(try("ENTITY::DOES_ENTITY_EXIST", "h->b", h)) then
				try("ENTITY::FREEZE_ENTITY_POSITION", "h,b->", h, false)
			end
		end
	end
end

local function set_flight(go)
	if flying == go then return end
	flying = go
	if valid(me) then
		try("ENTITY::SET_ENTITY_HAS_GRAVITY", "h,b->", me, not go)
		if not go and lean_was then
			try("ENTITY::SET_ENTITY_ROTATION", "h,v3,i32,b->", me, 0.0, 0.0, cam and cam.yaw or 0.0, 2, true)
		end
	end
	lean, lean_was = 0, nil
	vx, vy, vz = 0, 0, go and 8 or 0
end

-- The look: kara_e.asi makes the ped kara_e and gives the player him, and the lead again when the hero goes (the game's
-- SET_PLAYER_MODEL does nothing). Never in a car, in the air or while dead.
--   body: "me", "asked" (he is on his way), "hero", "back" (the lead is on the way), "none" (there is no such body)
local body, asked, answered = "me", 0, false
local function powers(go)
	try("ENTITY::SET_ENTITY_INVINCIBLE", "h,b->", me, go)
	try("ENTITY::SET_ENTITY_CAN_BE_DAMAGED", "h,b->", me, not go)
	try("ENTITY::SET_ENTITY_PROOFS", "h,i32,b->", me, go and 255 or 0, false)   -- (bullets, fire, blasts, falls, blows, steam, water)
	try("PED::SET_PED_CAN_RAGDOLL", "h,b->", me, not go)
end
-- The game may take any of it away by itself (a fall, a cutscene, another script): it is given again twice a second.
local function stay_alive()
	if clock < alive_at then return end
	alive_at = clock + 0.5
	try("ENTITY::SET_ENTITY_CAN_BE_DAMAGED", "h,b->", me, false)
	try("ENTITY::SET_ENTITY_PROOFS", "h,i32,b->", me, 255, false)
	try("PED::SET_PED_CAN_RAGDOLL", "h,b->", me, false)
	local has, most = try("ENTITY::GET_ENTITY_HEALTH", "h->i32", me), try("ENTITY::GET_ENTITY_MAX_HEALTH", "h,b->i32", me, false)
	if type(has) == "number" and type(most) == "number" and has > 0 and has < most then
		try("ENTITY::SET_ENTITY_HEALTH", "h,i32,h,b,b->", me, most, ZERO, false, false)
	end
	if yes(try("FIRE::IS_ENTITY_ON_FIRE", "h->b", me)) then try("FIRE::STOP_ENTITY_FIRE", "h,b,b->", me, false, false) end
end
local function ask(what, name)
	body, asked, answered = what, clock, false
	if not pcall(vise.events.emit, name, 1) then log("no events here") end
end
local function no_body(why)
	log("powers only: " .. why)
	if on then say("E - KARAKTER GELMEDI, SADECE GUCLER") end
	body = "none"
end
local function look_tick(free)
	if on and CONFIG.look and body == "me" and free and not flying then
		ask("asked", "kara_e:hero")
	elseif not on and body == "hero" and free then
		ask("back", "kara_e:me")
	elseif body == "asked" and not answered and clock > asked + 5 then
		no_body("kara_e.asi does not answer")
	end
end

local let_go
-- at_once: the player is somebody else already, or the script goes; otherwise he keeps his safety until he stands.
local function set_hero(go, at_once)
	if on == go then
		if at_once and soft and valid(me) then soft = false powers(false) end
		return
	end
	on = go
	high = nil
	if not go then
		let_go()
		set_flight(false)
		thaw(true)
		xray, people, rays, marks, cross, glows, puffs, thrown, hand.at = false, {}, {}, {}, nil, {}, {}, {}, nil
	end
	if valid(me) and (go or at_once) then powers(go) end
	soft = not go and not at_once
	if go and body == "none" then body = "me" end
	log(go and "on" or "off")
	say(go and "E" or "E - KAPALI")
end

local b_ped = buffer.create(16)
local function other(h) return valid(h) and h ~= me and h ~= lead end
-- The person nearest to a place, no further away than that.
local function nearest(x, y, z, reach)
	if not yes(try("PED::GET_CLOSEST_PED", "v3,f32,b,b,buf,b,b,b,b->b", x, y, z, reach, true, true, b_ped, false, true, true, true)) then return nil end
	local h = buffer.readstring(b_ped, 0, 16)
	return other(h) and h or nil
end
local function near(x, y, z, reach, each)
	local seen = {}
	for i = 0, 8 do
		local a = i * math.pi / 4
		local r = i == 8 and 0 or reach * 0.6
		local h = nearest(x + math.cos(a) * r, y + math.sin(a) * r, z, reach * 0.5)
		if h and not seen[h] then
			seen[h] = true
			each(h)
		end
	end
end

-- Sends somebody flying: he falls limp, and keeps the speed through the moments his body needs for that.
local function launch(h, x, y, z)
	if is_ped(h) then
		try("PED::SET_PED_CAN_RAGDOLL", "h,b->", h, true)
		try("TASK::TASK_KNOCKED_OUT", "h,i32,b->", h, 5000, false)
		thrown[h] = { x = x, y = y, z = z, since = clock }
		try("ENTITY::SET_ENTITY_VELOCITY", "h,v3->", h, x, y, z)
	else
		push(h, x * CONFIG.blow_force / CONFIG.blow_speed, y * CONFIG.blow_force / CONFIG.blow_speed, CONFIG.blow_lift)
	end
end
local function fly_on()
	for h, v in thrown do
		local t = clock - v.since
		if t > 0.2 or not valid(h) or not yes(try("ENTITY::DOES_ENTITY_EXIST", "h->b", h)) then
			thrown[h] = nil
		else
			try("ENTITY::SET_ENTITY_VELOCITY", "h,v3->", h, v.x, v.y, v.z - 9.8 * t)
		end
	end
end

local function fly(dt, dx, dy, dz, yaw, upright)
	local f = (down.w and 1 or 0) - (down.s and 1 or 0)
	local r = (down.d and 1 or 0) - (down.a and 1 or 0)
	local tx, ty = dx * f + math.cos(yaw) * r, dy * f + math.sin(yaw) * r
	local tz = dz * f + (down.space and 1 or 0) - (down.ctrl and 1 or 0)
	local l = math.sqrt(tx * tx + ty * ty + tz * tz)
	local speed = down.shift and CONFIG.fly_fast or CONFIG.fly_speed
	if l > 0 then tx, ty, tz = tx / l * speed, ty / l * speed, tz / l * speed end
	local k = math.min(1, dt * CONFIG.fly_turn)
	vx, vy, vz = vx + (tx - vx) * k, vy + (ty - vy) * k, vz + (tz - vz) * k
	try("ENTITY::SET_ENTITY_VELOCITY", "h,v3->", me, vx, vy, vz)
	-- He lies forward the faster he goes. If the game does not keep him that way it is given up, and he flies upright.
	local ahead = -vx * math.sin(yaw) + vy * math.cos(yaw)
	local want = (upright or f <= 0) and 0 or -CONFIG.fly_lean * math.clamp(ahead / 90, 0, 1)
	lean += (want - lean) * math.min(1, dt * 4)
	if lean_bad < 10 and (lean < -0.02 or lean_was) then
		if lean_was and lean_was < -0.4 then
			local px = try("ENTITY::GET_ENTITY_ROTATION", "h,i32->v3", me, 2)
			if type(px) ~= "number" or math.abs(px - lean_was) > 0.35 then lean_bad += 1 else lean_bad = math.max(0, lean_bad - 1) end
			if lean_bad == 10 then log("the game does not keep him lying forward (" .. tostring(px) .. "): he flies upright") end
		end
		lean_was = lean < -0.02 and lean or nil
		try("ENTITY::SET_ENTITY_ROTATION", "h,v3,i32,b->", me, lean_was or 0.0, 0.0, yaw, 2, true)
	else
		try("ENTITY::SET_ENTITY_HEADING", "h,f32->", me, yaw)
	end
end

-- The camera of this tick: its place, and how large a metre one metre away is, in heights of the picture.
local function see(x, y, z, dx, dy, dz, yaw)
	local cx, cy, cz = try("CAM::GET_GAMEPLAY_CAM_COORD", "->v3")
	if type(cx) ~= "number" or type(cy) ~= "number" or type(cz) ~= "number" then cx, cy, cz = x - dx * 3, y - dy * 3, z + 0.6 - dz * 3 end
	local fov = try("CAM::GET_FINAL_RENDERED_CAM_FOV", "->f32")
	if type(fov) == "number" and fov > 3.2 then fov = math.rad(fov) end
	if type(fov) ~= "number" or fov < 0.1 or fov > 2.6 then fov = 0.87 end
	cam = { x = cx, y = cy, z = cz, dx = dx, dy = dy, dz = dz, yaw = yaw, scale = 0.5 / math.tan(fov / 2) }
end
-- How large something of that size is there, in heights of the picture.
local function large(x, y, z, size)
	return size * cam.scale / math.max(0.3, (x - cam.x) * cam.dx + (y - cam.y) * cam.dy + (z - cam.z) * cam.dz)
end
-- What is in the middle of the picture, behind the hero (and behind whom he holds).
local function aimed(x, y, z, reach)
	local d = math.max(0, (x - cam.x) * cam.dx + (y - cam.y) * cam.dy + (z - cam.z) * cam.dz) + (hand.man and 1.7 or 0.4)
	return ray(cam.x + cam.dx * d, cam.y + cam.dy * d, cam.z + cam.dz * d, cam.dx, cam.dy, cam.dz, reach)
end

local function bone(id, a, b, c)
	local x, y, z = try("PED::GET_PED_BONE_COORDS", "h,u32,v3->v3", me, id, a, b, c)
	if type(x) == "number" and type(y) == "number" and type(z) == "number" then return { x = x, y = y, z = z } end
	return nil
end
local function apart(a, b) return math.sqrt((a.x - b.x) ^ 2 + (a.y - b.y) ^ 2 + (a.z - b.z) ^ 2) end
-- His face as it is on this frame: both eyes, the mouth, which way it looks, and what hides things behind it.
local face_said = false
local function face(x, y, z, yaw)
	local l, r = bone(HEAD, EYE_UP, EYE_ON, -EYE_SIDE), bone(HEAD, EYE_UP, EYE_ON, EYE_SIDE)
	local mouth, out = bone(HEAD, 0.0195, 0.125, 0.0), bone(HEAD, EYE_UP, EYE_ON + 1, 0.0)
	local head, chest = bone(HEAD, 0.075, 0.0, 0.0), bone(CHEST, 0.0, 0.0, 0.0)
	local middle = { x = x, y = y, z = z }
	if l and r and mouth and out and head and chest and math.abs(apart(l, r) - 2 * EYE_SIDE) < 0.02 and apart(head, middle) > 0.35 then
		local fx, fy, fz = out.x - (l.x + r.x) / 2, out.y - (l.y + r.y) / 2, out.z - (l.z + r.z) / 2
		return { eyes = { l, r }, mouth = mouth, fx = fx, fy = fy, fz = fz,
			hides = { { head, 0.088 }, { chest, 0.2 }, { middle, 0.2 } } }
	end
	if not face_said then
		face_said = true
		log("no head bone: the eyes are where they stand on an upright body")
	end
	local fx, fy = -math.sin(yaw), math.cos(yaw)
	local function at(f, s, u) return { x = x + fx * f + fy * s, y = y + fy * f - fx * s, z = z + u } end
	return { eyes = { at(0.08, -EYE_SIDE, 0.70), at(0.08, EYE_SIDE, 0.70) }, mouth = at(0.12, 0, 0.66), fx = fx, fy = fy, fz = 0,
		hides = { { at(0, 0, 0.72), 0.088 }, { at(0, 0, 0.25), 0.2 }, { middle, 0.2 } } }
end
local function hidden(x, y, z, hides)
	local vx_, vy_, vz_ = x - cam.x, y - cam.y, z - cam.z
	local l = math.sqrt(vx_ * vx_ + vy_ * vy_ + vz_ * vz_)
	if l < 0.01 then return false end
	vx_, vy_, vz_ = vx_ / l, vy_ / l, vz_ / l
	for _, s in hides do
		local ox, oy, oz = s[1].x - cam.x, s[1].y - cam.y, s[1].z - cam.z
		local a = ox * vx_ + oy * vy_ + oz * vz_
		if a > 0 and a < l - 0.005 and ox * ox + oy * oy + oz * oz - a * a < s[2] * s[2] then return true end
	end
	return false
end
-- One ray of light from a point of his face: what of it can be seen (not what his own head and body cover), on the screen.
local function shine(from, tx, ty, tz, hides, near_size, far_size)
	local dx, dy, dz = tx - from.x, ty - from.y, tz - from.z
	local l = math.sqrt(dx * dx + dy * dy + dz * dz)
	if l < 0.05 then return end
	dx, dy, dz = dx / l, dy / l, dz / l
	local a = 0
	for i = 0, 200 do
		local t = i * 0.01 + i * i * 0.0001            -- (fine at the face, coarser further out: 6 metres in all)
		if t > l then break end
		if hidden(from.x + dx * t, from.y + dy * t, from.z + dz * t, hides) then a = t + 0.005 end
	end
	if a >= l then return end
	local function at(t) return from.x + dx * t, from.y + dy * t, from.z + dz * t end
	local b = l
	local ax, ay = on_screen(at(a))
	local bx, by = on_screen(at(b))
	if not ax and not bx then return end
	if not ax or not bx then                       -- one end is beside the picture: as far as the other can be followed
		local seen, gone = ax and a or b, ax and b or a
		local sx, sy = ax or bx, ay or by
		for _ = 1, 14 do
			local m = (seen + gone) / 2
			local mx, my = on_screen(at(m))
			if mx then seen, sx, sy = m, mx, my else gone = m end
		end
		if ax then b, bx, by = seen, sx, sy else a, ax, ay = seen, sx, sy end
	end
	local function size(t) return near_size + (far_size - near_size) * t / l end
	local x1, y1, z1 = at(a)
	local x2, y2, z2 = at(b)
	table.insert(rays, { ax, ay, bx, by, large(x1, y1, z1, size(a)), large(x2, y2, z2, size(b)) })
	if a == 0 then table.insert(glows, { ax, ay, math.min(0.05, large(x1, y1, z1, 0.03)) }) end
end

local function light(x, y, z, r, g, b, reach, strong)
	try("GRAPHICS::DRAW_LIGHT_WITH_RANGE", "v3,i32,i32,i32,f32,f32->", x, y, z, r, g, b, reach, strong)
end
-- Turns body and head to what is aimed at. true: his face looks there.
local function turn_to(f, tx, ty, tz, yaw)
	if not flying then try("ENTITY::SET_ENTITY_HEADING", "h,f32->", me, yaw) end
	try("PED::SET_IK_TARGET", "h,i32,h,i32,v3,i32,i32,i32->", me, 1, ZERO, -1, tx, ty, tz, 0, 100, 250)
	local dx, dy, dz = tx - f.mouth.x, ty - f.mouth.y, tz - f.mouth.z
	local l = math.sqrt(dx * dx + dy * dy + dz * dz)
	return l > 0.01 and (dx * f.fx + dy * f.fy + dz * f.fz) / l > 0.35
end

local function beam(x, y, z, yaw)
	local f = face(x, y, z, yaw)
	local ex, ey, ez = (f.eyes[1].x + f.eyes[2].x) / 2, (f.eyes[1].y + f.eyes[2].y) / 2, (f.eyes[1].z + f.eyes[2].z) / 2
	local tx, ty, tz = aimed(x, y, z, CONFIG.beam_reach)
	local there = turn_to(f, tx, ty, tz, yaw)
	light(ex + f.fx * 0.12, ey + f.fy * 0.12, ez + f.fz * 0.12, 255, 25, 10, 0.9, 4.0)   -- his eyes light his own face
	if not there then return end
	-- From the eyes themselves something nearer may be in the way.
	local dx, dy, dz = tx - ex, ty - ey, tz - ez
	local l = math.sqrt(dx * dx + dy * dy + dz * dz)
	if l < 0.3 then return end
	dx, dy, dz = dx / l, dy / l, dz / l
	local hx, hy, hz, who, met = ray(ex + dx * 0.15, ey + dy * 0.15, ez + dz * 0.15, dx, dy, dz, math.min(l + 0.5, CONFIG.beam_reach))
	for _, eye in f.eyes do shine(eye, hx, hy, hz, f.hides, 0.008, 0.008) end
	l = math.sqrt((hx - ex) ^ 2 + (hy - ey) ^ 2 + (hz - ez) ^ 2)
	for _, t in { 3, 8, 16 } do
		if t < l - 1 then light(ex + dx * t, ey + dy * t, ez + dz * t, 255, 25, 10, 3.5, 2.0) end
	end
	if not met then return end
	light(hx - dx * 0.2, hy - dy * 0.2, hz - dz * 0.2, 255, 30, 10, 6.0, 12.0)
	local sx, sy = on_screen(hx, hy, hz)
	if sx then table.insert(glows, { sx, sy, math.min(0.05, large(hx, hy, hz, 0.16)) }) end
	if clock < beam_at then return end
	beam_at = clock + CONFIG.beam_every
	if who and is_ped(who) then
		try("ENTITY::SET_ENTITY_HEALTH", "h,i32,h,b,b->", who, 0, ZERO, false, false)
	else
		try("FIRE::ADD_OWNED_EXPLOSION", "h,v3,i32,f32,b,b,f32->", me, hx, hy, hz, 0, CONFIG.beam_damage, true, false, 0.2)
	end
end

local function breath(x, y, z, yaw)
	local f = face(x, y, z, yaw)
	local tx, ty, tz = aimed(x, y, z, CONFIG.breath_reach)
	if not turn_to(f, tx, ty, tz, yaw) then return end
	local m = f.mouth
	local dx, dy, dz = tx - m.x, ty - m.y, tz - m.z
	local l = math.sqrt(dx * dx + dy * dy + dz * dz)
	if l < 0.3 then return end
	dx, dy, dz = dx / l, dy / l, dz / l
	local far = 0
	for _, side in { 0, -0.12, 0.12 } do
		local c, s = math.cos(side), math.sin(side)
		local rx, ry = dx * c - dy * s, dx * s + dy * c
		local hx, hy, hz, who = ray(m.x + rx * 0.2, m.y + ry * 0.2, m.z + dz * 0.2, rx, ry, dz, CONFIG.breath_reach)
		if side == 0 then far = math.sqrt((hx - m.x) ^ 2 + (hy - m.y) ^ 2 + (hz - m.z) ^ 2) end
		if who and who ~= hand.man and who ~= lead and not frozen[who] then
			frozen[who] = clock + CONFIG.frozen_for
			if is_ped(who) then try("TASK::TASK_STAND_STILL", "h,i32->", who, CONFIG.frozen_for * 1000) end
			try("ENTITY::FREEZE_ENTITY_POSITION", "h,b->", who, true)
		end
	end
	local r = math.min(far, 9)
	-- Small clouds that leave the mouth, grow, drift apart and fade.
	for i = 1, 18 do
		local t = (i / 18 + clock * 0.9) % 1
		local way = t * r
		local wide = 0.03 + way * 0.10
		local s1, s2 = math.sin(i * 2.4 + 1) * wide * 0.8, math.sin(i * 4.1 + 4) * wide * 0.8
		local px, py, pz = m.x + dx * way - dy * s1, m.y + dy * way + dx * s1, m.z + dz * way + s2
		if not hidden(px, py, pz, f.hides) then
			local u, v = on_screen(px, py, pz)
			if u then table.insert(puffs, { u, v, math.min(0.4, large(px, py, pz, wide)), math.min(1, t * 8) * (1 - t) }) end
		end
	end
end

local function blow(x, y, z, dx, dy, dz)
	for _, side in { 0, -0.35, 0.35 } do
		local c, s = math.cos(side), math.sin(side)
		local rx, ry = dx * c - dy * s, dx * s + dy * c
		local _, _, _, who = ray(x, y, z + 0.2, rx, ry, dz * 0.3, CONFIG.blow_reach)
		if who and who ~= lead then
			launch(who, dx * CONFIG.blow_speed, dy * CONFIG.blow_speed, 6)
			try("CAM::SHAKE_GAMEPLAY_CAM", "u32,f32->", vise.joaat("SMALL_EXPLOSION_SHAKE"), 0.15)
			return
		end
	end
end

-- Mouse 1 held: whom he can take. Who is aimed at first, then whoever stands before him.
local function may_take(h, x, y, z)
	if not h or not other(h) or frozen[h] or not is_ped(h) or yes(try("ENTITY::IS_ENTITY_DEAD", "h->b", h))
		or yes(try("PED::IS_PED_IN_ANY_VEHICLE", "h,b,b,b->b", h, false, false, false)) then return false end
	local hx, hy, hz = where(h)
	return hx ~= nil and (hx - x) ^ 2 + (hy - y) ^ 2 + (hz - z) ^ 2 < CONFIG.grab_reach ^ 2
end
local function find_man(x, y, z, yaw)
	local _, _, _, who = aimed(x, y, z, CONFIG.grab_reach + 2)
	if may_take(who, x, y, z) then return who end
	who = nearest(x - math.sin(yaw) * 1.6, y + math.cos(yaw) * 1.6, z, 2.3)
	return may_take(who, x, y, z) and who or nil
end
local HOLD_ON, HOLD_UP = 0.62, 0.14            -- how far before him, and how high off the ground (metres)
local function take(h)
	hand.man, hand.tries = h, 0
	thrown[h] = nil
	try("PED::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", "h,b->", h, true)
	try("TASK::CLEAR_PED_TASKS_IMMEDIATELY", "h,b,b->", h, false, false)
	try("PED::SET_PED_CAN_RAGDOLL", "h,b->", h, false)
	try("TASK::TASK_STAND_STILL", "h,i32->", h, -1)
end
local function carry(x, y, z, yaw)
	local h = hand.man
	if not yes(try("ENTITY::IS_ENTITY_ATTACHED_TO_ENTITY", "h,h->b", h, me)) then
		if hand.tries < 6 then
			hand.tries += 1
			try("ENTITY::ATTACH_ENTITY_TO_ENTITY", "h,h,i32,v3,v3,b,b,b,b,i32->", h, me, -1, 0.0, HOLD_ON, HOLD_UP, 0.0, 0.0, math.pi,
				false, false, false, true, 2)
			if hand.tries == 6 then log("he cannot be tied to the hero: carried by his place") end
		else                                       -- (the feet's height; the body's middle is 0.95 above it)
			try("ENTITY::SET_ENTITY_COORDS", "h,v3,b,b,b,b,f32->", h, x - math.sin(yaw) * HOLD_ON, y + math.cos(yaw) * HOLD_ON,
				z + HOLD_UP - 0.95, false, true, true, false, -1.0)
			try("ENTITY::SET_ENTITY_HEADING", "h,f32->", h, yaw + math.pi)
		end
	end
	-- The right arm reaches for the neck.
	try("PED::SET_IK_TARGET", "h,i32,h,i32,v3,i32,i32,i32->", me, 4, h, NECK, 0.0, 0.0, 0.0, 0, 150, 250)
end
-- Opens the hand; with a speed he is thrown.
function let_go(tx, ty, tz)
	local h = hand.man
	hand.man = nil
	if not h or not valid(h) or not yes(try("ENTITY::DOES_ENTITY_EXIST", "h->b", h)) then return end
	try("ENTITY::DETACH_ENTITY", "h,b,b->", h, true, true)
	try("PED::SET_PED_CAN_RAGDOLL", "h,b->", h, true)
	try("PED::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", "h,b->", h, false)
	if tx then launch(h, tx, ty, tz) else try("TASK::CLEAR_PED_TASKS", "h,b,b->", h, true, false) end
end
local function throw(x, y, z, yaw)
	local tx, ty, tz = aimed(x, y, z, 200)
	local ax, ay, az = tx - (x - math.sin(yaw) * HOLD_ON), ty - (y + math.cos(yaw) * HOLD_ON), tz - (z + HOLD_UP)
	local l = math.max(0.1, math.sqrt(ax * ax + ay * ay + az * az))
	local v = CONFIG.throw_slow + (CONFIG.throw_fast - CONFIG.throw_slow) * hand.power
	local arc = 4.9 * math.min(l / v, 1.2)          -- what he falls on the way, so that he comes down where the cross is
	let_go(ax / l * v, ay / l * v, az / l * v + arc)
	try("CAM::SHAKE_GAMEPLAY_CAM", "u32,f32->", vise.joaat("SMALL_EXPLOSION_SHAKE"), 0.06 + 0.16 * hand.power)
end

local function off(control, related) try("PAD::DISABLE_CONTROL_ACTION", "i32,u32,b->", 0, control, related) end
local function hands(dt, x, y, z, dx, dy, dz, yaw)
	-- A gun that is being aimed: the mouse is the game's.
	if not hand.at and down.aim and yes(try("WEAPON::IS_PED_ARMED", "h,i32->b", me, 4)) then return end
	if clock >= punch_until then
		off(ATTACK, true)
		off(PUNCH, true)
		for _, c in GAMES_HANDS do off(c, false) end
	end
	if hit("blow") then hand.at, hand.power, hand.up = clock, 0.5, 1 end
	if not hand.at then return end
	off(AIM, true)
	local long = clock - hand.at >= CONFIG.hold_after
	if down.blow then
		if down.aim then
			hand.power += hand.up * dt / CONFIG.power_time
			if hand.power >= 1 then hand.power, hand.up = 1, -1 elseif hand.power <= 0 then hand.power, hand.up = 0, 1 end
		end
		if hand.man and not yes(try("ENTITY::DOES_ENTITY_EXIST", "h->b", hand.man)) then hand.man = nil end
		if long then
			if not hand.man then
				local h = find_man(x, y, z, yaw)
				if h then take(h) end
			end
			if not flying then try("ENTITY::SET_ENTITY_HEADING", "h,f32->", me, yaw) end
			if hand.man then carry(x, y, z, yaw) end
		end
		if long or down.aim then cross = { hand.power, hand.man ~= nil } end
		return
	end
	hand.at = nil
	if hand.man then
		throw(x, y, z, yaw)
	elseif not long then
		blow(x, y, z, dx, dy, dz)
		if not flying then                          -- the game's own punch, for the look of it
			punch_until = clock + 0.15
			try("PAD::SET_CONTROL_VALUE_NEXT_FRAME", "i32,u32,f32->b", 0, PUNCH, 1.0)
		end
	end
end

local scan = 0
-- Some of the places around at a time, so that no tick is long; who was found stays for three seconds.
local function look_through(x, y, z)
	for _ = 1, 4 do
		scan = (scan + 1) % 25
		local r, a = 0, 0
		if scan > 8 then r, a = 0.72, (scan - 9) * math.pi / 8 elseif scan > 0 then r, a = 0.33, (scan - 1) * math.pi / 4 end
		r *= CONFIG.xray_reach
		local h = nearest(x + math.cos(a) * r, y + math.sin(a) * r, z, CONFIG.xray_reach * 0.28)
		if h then people[h] = clock + 3 end
	end
	for h, till in people do
		if clock > till or h == hand.man or not valid(h) or not yes(try("ENTITY::DOES_ENTITY_EXIST", "h->b", h)) then
			people[h] = nil
			continue
		end
		local hx, hy, hz = where(h)
		if hx then
			local tx, ty = on_screen(hx, hy, hz + 0.95)
			local ux, uy = on_screen(hx, hy, hz - 0.95)
			if tx and ux then table.insert(marks, { tx, ty, uy }) end
		end
	end
end

local function tick(dt)
	clock += dt
	keys()
	local now = try("PLAYER::PLAYER_PED_ID", "->h")
	if not valid(now) then return end
	if now ~= me then
		if body == "asked" or body == "back" then   -- the hero comes, or goes
			let_go()
			lead = body == "asked" and me or nil
			me = now
			soft = false
			powers(on)
		else                                        -- the other lead, or a new game: hers and his things are put back
			set_hero(false, true)
			me, lead = now, nil
			if body ~= "me" then powers(false) end   -- (the lead had them while the hero was on his way)
		end
	end
	if hit("hero") then set_hero(not on) end
	if not on and not soft and (body == "me" or body == "none") then return end
	local dead = yes(try("ENTITY::IS_ENTITY_DEAD", "h->b", me))
	local driving = yes(try("PED::IS_PED_IN_ANY_VEHICLE", "h,b,b,b->b", me, false, false, false))
	local air = yes(try("ENTITY::IS_ENTITY_IN_AIR", "h->b", me))
	if soft and (dead or driving or not air) and body ~= "back" and body ~= "hero" then
		soft = false
		powers(false)
	end
	look_tick(not dead and not driving and not air)
	if not on then return end
	rays, marks, cross, glows, puffs = {}, {}, nil, {}, {}
	thaw(false)
	fly_on()
	local x, y, z = where(me)
	climb = high and z and (z - high) / dt or 0
	high = z
	local dx, dy, dz, yaw = look()
	if dead then return set_hero(false, true) end
	stay_alive()
	if x == nil or dx == nil then return end
	see(x, y, z, dx, dy, dz, yaw)
	if hit("xray") then
		xray = not xray
		people = {}
	end
	if hit("fly") and not driving then set_flight(not flying) end
	if driving and flying then set_flight(false) end
	if flying and down.ctrl and not down.w then         -- down onto the ground: he stands there
		local _, _, _, _, ground = ray(x, y, z, 0.0, 0.0, -1.0, 1.25)
		if ground then set_flight(false) end
	end
	if flying then
		fly(dt, dx, dy, dz, yaw, down.beam or down.breath or hand.at ~= nil)
	elseif not driving and down.alt and down.w then
		try("ENTITY::SET_ENTITY_VELOCITY", "h,v3->", me, -math.sin(yaw) * CONFIG.run_speed, math.cos(yaw) * CONFIG.run_speed, math.clamp(climb, -30, 2))
		try("ENTITY::SET_ENTITY_HEADING", "h,f32->", me, yaw)
	end
	if driving then
		let_go()
		hand.at = nil
	else
		hands(dt, x, y, z, dx, dy, dz, yaw)
	end
	-- Coming down hard shakes the ground and throws who stands there.
	if air then
		fall = math.max(fall * 0.9, -climb)
	elseif fall > 0 then
		if fall >= CONFIG.slam_speed then
			try("CAM::SHAKE_GAMEPLAY_CAM", "u32,f32->", vise.joaat("LARGE_EXPLOSION_SHAKE"), 0.4)
			near(x, y, z, 12, function(h)
				local hx, hy = where(h)
				if hx and h ~= hand.man then
					local l = math.max(1, math.sqrt((hx - x) ^ 2 + (hy - y) ^ 2))
					launch(h, (hx - x) / l * 14, (hy - y) / l * 14, 9)
				end
			end)
		end
		fall = 0
	end
	if not driving then
		if down.beam then beam(x, y, z, yaw) elseif down.breath then breath(x, y, z, yaw) end
	end
	if xray then look_through(x, y, z) end
end

-- A light that gets narrower (or wider) along its way, out of thin lines side by side: brightest in the middle.
-- w, h: the picture; ha, hb: half its width at both ends, in pixels.
local function fan(q, w, h, ha, hb, r, g, b, a)
	local ax, ay, bx, by = q[1] * w, q[2] * h, q[3] * w, q[4] * h
	local lx, ly = bx - ax, by - ay
	local l = math.sqrt(lx * lx + ly * ly)
	local nx, ny = 1, 0
	if l > 0.5 then nx, ny = -ly / l, lx / l end
	local most = math.max(ha, hb)
	local n = math.clamp(math.ceil(most), 1, 18)
	local thick = math.max(1, 2 * most / n * 1.25)
	for i = 0, n - 1 do
		local u = n == 1 and 0 or (i + 0.5) / n * 2 - 1
		vise.ui.draw_line(ax + nx * ha * u, ay + ny * ha * u, bx + nx * hb * u, by + ny * hb * u, r, g, b, a * (1 - 0.85 * u * u), thick)
	end
end
-- A disc, and a ring from one angle to another (0: up, clockwise).
local function disc(x, y, radius, r, g, b, a, parts)
	local step = math.max(1, radius / (parts or 12))
	local k = -radius + step / 2
	while k < radius do
		local s = math.sqrt(math.max(0, radius * radius - k * k))
		vise.ui.draw_line(x - s, y + k, x + s, y + k, r, g, b, a, step)
		k += step
	end
end
local function ring(x, y, radius, from, to, r, g, b, a, thick)
	local n = math.max(1, math.ceil((to - from) / 0.16))
	for i = 0, n - 1 do
		local p, q = from + (to - from) * i / n, from + (to - from) * (i + 1) / n
		vise.ui.draw_line(x + math.sin(p) * radius, y - math.cos(p) * radius, x + math.sin(q) * radius, y - math.cos(q) * radius, r, g, b, a, thick)
	end
end

local function draw()
	if not on and clock > note_until then return end
	local ok, w, h = pcall(vise.ui.viewport_size)
	if not ok or type(w) ~= "number" or type(h) ~= "number" or w < 1 then return end
	if clock <= note_until then vise.ui.draw_text(w * 0.5 - 20, h * 0.86, note, 0.92, 0.92, 0.92, 1.0) end
	for _, m in marks do
		local t = math.max(2, (m[3] - m[2]) * h)
		local b = t * 0.4
		vise.ui.draw_rect(m[1] * w - b / 2, m[2] * h, b, t, 0.75, 0.85, 1.0, 0.28, 3.0)
	end
	for _, q in rays do
		local a, b = q[5] * h, q[6] * h
		local k = 1 + 0.12 * math.sin(clock * 43)           -- it lives a little
		a, b = math.clamp(a, 1.0, 40), math.clamp(b, 0.6, 40)
		fan(q, w, h, a * 5 * k, b * 5 * k, 1.0, 0.04, 0.02, 0.07)
		fan(q, w, h, a * 2.2 * k, b * 2.2 * k, 1.0, 0.12, 0.05, 0.30)
		fan(q, w, h, a, b, 1.0, 0.80, 0.66, 0.90)
	end
	for _, p in puffs do
		local s = math.max(2, p[3] * h)
		for _, k in { 1, 0.72, 0.42 } do disc(p[1] * w, p[2] * h, s * k, 0.80, 0.92, 1.0, 0.085 * p[4], 7) end
	end
	for _, g in glows do
		local s = math.max(3, g[3] * h)
		disc(g[1] * w, g[2] * h, s * 1.6, 1.0, 0.05, 0.02, 0.10)
		disc(g[1] * w, g[2] * h, s, 1.0, 0.10, 0.04, 0.18)
		disc(g[1] * w, g[2] * h, s * 0.55, 1.0, 0.30, 0.15, 0.35)
		disc(g[1] * w, g[2] * h, s * 0.28, 1.0, 0.88, 0.75, 0.85)
	end
	if cross then
		local x, y, u, p = w * 0.5, h * 0.5, h / 1080, cross[1]
		local r, g, b = 1.0, math.clamp(1.9 - 1.8 * p, 0, 1), math.clamp(1 - 2 * p, 0, 1)
		disc(x, y, 2.5 * u, 1, 1, 1, 0.95)
		ring(x, y, 15 * u, 0, math.pi * 2, 1, 1, 1, cross[2] and 0.9 or 0.45, 1.6 * u)
		ring(x, y, 24 * u, 0, math.pi * 2, 0, 0, 0, 0.35, 5 * u)
		if p > 0.01 then ring(x, y, 24 * u, 0, math.pi * 2 * p, r, g, b, 0.95, 4 * u) end
		vise.ui.draw_text(x + 36 * u, y - 8, "GUC " .. math.floor(p * 100 + 0.5) .. "%", r, g, b, 1.0)
	end
end

local broken = 0
vise.on_tick(function(dt)
	if broken >= 5 then return end
	local ok, why = pcall(tick, (type(dt) == "number" and dt > 0 and dt < 1) and dt or 1 / 30)
	if not ok then
		broken += 1
		log("tick: " .. tostring(why))
		if broken >= 5 then
			pcall(set_hero, false, true)
			log("stopped")
		end
	end
end)
local draw_said = false
pcall(vise.ui.on_hud, function()
	local ok, why = pcall(draw)
	if not ok and not draw_said then
		draw_said = true
		log("drawing: " .. tostring(why))
	end
end)
pcall(vise.events.on, "kara_e_is", function(what)
	if type(what) ~= "string" then return end
	answered = true
	if what == "hero" then
		body = "hero"
		if not on then ask("back", "kara_e:me") end          -- (switched off while he was on his way)
	elseif what == "me" then
		local own = body == "back" or body == "asked"
		body = "me"
		if on and not own then set_hero(false, true) end           -- the game wanted its lead: a mission, a save loaded
	elseif string.sub(what, 1, 6) == "failed" then
		if body == "asked" then no_body(what) else log(what) end
	end
end)
pcall(vise.on_unload, function()
	pcall(set_hero, false, true)
	if body ~= "me" and body ~= "none" then pcall(vise.events.emit, "kara_e:me", 1) end
end)
log("loaded; N switches the hero on")
