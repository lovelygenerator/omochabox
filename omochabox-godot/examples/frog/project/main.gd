extends Node2D
## かえるの川わたりの画面。ルールは書かない。
##   1. 固定ティック(物理フレーム = 10Hz)で Sim.step() を呼ぶ
##   2. 前ティックと今ティックの view を補間して描く
##   3. 出来事から演出を作り、キー入力をコマンドの1行に変える
##
## 操作: 矢印キー / WASD = 跳ぶ、Enter = 始める、Space = 一時停止、R = 最初から
## 引数(`--` の後): --play <台本> で再生、--shot <ティック> <png> で画像に保存して終了

const CELL := 48.0
const ORIGIN := Vector2(24, 44)
const FX_TICKS := 8
const BACKGROUND := Color(0.05, 0.06, 0.06)
const BANK := Color(0.22, 0.32, 0.18)
const ROAD := Color(0.16, 0.16, 0.18)
const WATER := Color(0.13, 0.25, 0.45)
const CAR := Color(0.90, 0.55, 0.20)
const LOG := Color(0.50, 0.33, 0.18)
const FROG := Color(0.45, 0.85, 0.35)
const NEST := Color(0.10, 0.18, 0.10)
const KEYS := {
	KEY_UP: "hop up", KEY_W: "hop up",
	KEY_DOWN: "hop down", KEY_S: "hop down",
	KEY_LEFT: "hop left", KEY_A: "hop left",
	KEY_RIGHT: "hop right", KEY_D: "hop right",
	KEY_ENTER: "start 1",
}

@onready var sim: FrogSim = $Sim
var board: Dictionary = FrogSim.board()
var view: Dictionary
var prev: Dictionary
var fx: Array[Dictionary] = []
## このティックに死んだか巣をうめた(跳びの補間をしない)
var warped := false
var paused := false
var shot_tick := -1
var shot_path := ""


func _ready() -> void:
	RenderingServer.set_default_clear_color(BACKGROUND)
	sim.rule_event.connect(_on_rule_event)
	view = sim.view()
	prev = view
	var args := OS.get_cmdline_user_args()
	var i := args.find("--play")
	if i >= 0:
		var error := sim.play(FileAccess.get_file_as_string(args[i + 1]))
		if error != "":
			push_error(error)
	i = args.find("--shot")
	if i >= 0:
		shot_tick = int(args[i + 1])
		shot_path = args[i + 2]


func _physics_process(_delta: float) -> void:
	if shot_tick >= 0:
		_take_shot()
	elif not paused:
		_step()


func _process(_delta: float) -> void:
	queue_redraw()


func _unhandled_key_input(event: InputEvent) -> void:
	var key := event as InputEventKey
	if not key.pressed or key.echo:
		return
	if key.keycode == KEY_SPACE:
		paused = not paused
	elif key.keycode == KEY_R:
		sim.reset()
		fx.clear()
		view = sim.view()
		prev = view
	elif KEYS.has(key.keycode) and not paused:
		sim.submit(KEYS[key.keycode])


func _step() -> void:
	warped = false
	for f in fx:
		f.left -= 1
	fx = fx.filter(func(f): return f.left > 0)
	sim.step()
	prev = view
	view = sim.view()


## 演出は出来事から作る(ルールの判断はしない)
func _on_rule_event(kind: StringName, data: Dictionary) -> void:
	match kind:
		&"Died":
			warped = true
			fx.append({"at": data.at, "color": Color.RED, "left": FX_TICKS})
		&"NestFilled":
			warped = true
			fx.append({"at": data.at, "color": Color.YELLOW, "left": FX_TICKS})


func _take_shot() -> void:
	set_physics_process(false)
	while sim.tick() < shot_tick:
		_step()
	paused = true
	queue_redraw()
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(shot_path)
	get_tree().quit()


## マスの左上の画面座標(y は上が奥)
func _corner(at: Vector2) -> Vector2:
	return ORIGIN + Vector2(at.x, board.size.y - 1 - at.y) * CELL


func _center(at: Vector2) -> Vector2:
	return _corner(at) + Vector2.ONE * CELL / 2


func _draw() -> void:
	var alpha := 1.0 if paused else Engine.get_physics_interpolation_fraction()
	_draw_ground()
	_draw_lanes(alpha)
	_draw_frog(alpha)
	for f in fx:
		var t: float = 1.0 - float(f.left) / FX_TICKS
		draw_arc(_center(f.at), CELL * (0.3 + t), 0, TAU, 32, Color(f.color, 1.0 - t), 3.0)
	# 盤の外を隠す(回り込みの写し)
	var width: float = board.size.x * CELL
	var height: float = board.size.y * CELL
	draw_rect(Rect2(0, ORIGIN.y, ORIGIN.x, height), BACKGROUND)
	draw_rect(Rect2(ORIGIN.x + width, ORIGIN.y, CELL * 2, height), BACKGROUND)
	_draw_hud()


func _draw_ground() -> void:
	var width: float = board.size.x * CELL
	for y in board.size.y:
		draw_rect(Rect2(_corner(Vector2(0, y)), Vector2(width, CELL)), BANK)
	for lane in board.lanes:
		draw_rect(Rect2(_corner(Vector2(0, lane.y)), Vector2(width, CELL)), WATER if lane.river else ROAD)
	for i in board.nests.size():
		var at := Vector2(board.nests[i], board.size.y - 1)
		draw_rect(Rect2(_corner(at), Vector2.ONE * CELL).grow(-4), NEST)
		if view.nests[i]:
			draw_circle(_center(at), CELL * 0.3, FROG)
		elif view.dragonfly == i:
			draw_circle(_center(at), CELL * 0.15, Color.SKY_BLUE)


func _draw_lanes(alpha: float) -> void:
	for i in board.lanes.size():
		var lane: Dictionary = board.lanes[i]
		# このティックに動いた列は、前の位置から向きの分だけ補間する
		var moved: bool = view.offsets[i] != prev.offsets[i] and prev.phase != "ready"
		var shift: float = lane.dir * (alpha - 1.0) if moved else 0.0
		var inset := 6.0 if lane.river else 8.0
		for x in view.lanes[i]:
			# 盤の端で回り込むので、左右の写しも描いて後で外側を隠す
			for wrap in [-1, 0, 1]:
				var corner := _corner(Vector2(x + shift + wrap * board.size.x, lane.y))
				draw_rect(Rect2(corner + Vector2(0, inset), Vector2(CELL, CELL - inset * 2)), LOG if lane.river else CAR)


func _draw_frog(alpha: float) -> void:
	if view.phase == "ready":
		return
	var now := Vector2(view.frog)
	var before := Vector2(prev.frog)
	if not warped and before.distance_to(now) <= 1.5:
		now = before.lerp(now, alpha)
	draw_circle(_center(now), CELL * 0.32, FROG)


func _draw_hud() -> void:
	var notes := {"ready": "  - press Enter", "clear": "  - CLEAR", "game_over": "  - GAME OVER"}
	var hud := "score %4d  lives %d  time %3d  tick %4d%s%s" % [
		view.score, view.lives, view.time_left, sim.tick(),
		notes.get(view.phase, ""), "  [PAUSED]" if paused and shot_tick < 0 else "",
	]
	draw_string(ThemeDB.fallback_font, Vector2(ORIGIN.x, 30), hud, HORIZONTAL_ALIGNMENT_LEFT, -1, 20)
