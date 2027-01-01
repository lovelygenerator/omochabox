extends Node2D
## 小競り合いの画面。ルールは書かない。見る人に見えるもの(Sim.view())だけを描く。
##   1. 固定ティック(物理フレーム = 30Hz)で Sim.step() を呼ぶ
##   2. 見えるユニットとノードを id で対応させ、前ティックとの間を補間する
##   3. 出来事から演出を作り、マウスとキーをコマンドの1行に変える(赤が自分、青は相手役)
##
## 操作: 左ドラッグ = 選ぶ(Shift で足す)、右クリック = 移動、A + 右クリック = 進撃、S = 停止、
##   1・2・3 = 歩兵・弓兵・騎兵を作る、V = 見る人、Space = 一時停止、R = 最初から
## 引数(`--` の後): --play <台本> で再生、--shot <ティック> <png> で画像に保存して終了

const Unit := preload("res://unit.gd")
const COLORS: Array[Color] = [Color(0.92, 0.32, 0.28), Color(0.32, 0.56, 0.96)]
const GROUND := Color(0.20, 0.25, 0.20)
const GRID := Color(0.26, 0.31, 0.26, 0.5)
const FOG := Color(0.06, 0.07, 0.06, 0.85)
const VIEWERS: Array[String] = ["red", "blue", "spectator", "referee"]
const ME := "red"
const ATTACK_TICKS := 6
const DEATH_TICKS := 18
const HIT_TICKS := 8

@onready var sim: SkirmishSim = $Sim
@onready var layer: Node2D = $Units
@onready var overlay: Node2D = $Overlay
var field: Dictionary = SkirmishSim.field()
var view: Dictionary
## 見えているユニットのノード(id で引く)
var units: Dictionary[int, Unit] = {}
var fog_texture: ImageTexture
var effects: Array[Dictionary] = []
var hit_ticks: Array[int] = [0, 0]
var drag_from := Vector2.INF
var script_source := ""
var paused := false
var shot_tick := -1
var shot_path := ""


func _ready() -> void:
	RenderingServer.set_default_clear_color(Color(0.05, 0.06, 0.06))
	sim.rule_event.connect(_on_rule_event)
	overlay.draw.connect(_draw_overlay)
	var args := OS.get_cmdline_user_args()
	var i := args.find("--play")
	if i >= 0:
		script_source = FileAccess.get_file_as_string(args[i + 1])
	i = args.find("--shot")
	if i >= 0:
		shot_tick = int(args[i + 1])
		shot_path = args[i + 2]
	_restart()


func _physics_process(_delta: float) -> void:
	if shot_tick >= 0:
		_take_shot()
	elif not paused:
		_step()


func _process(_delta: float) -> void:
	var alpha := 1.0 if paused else Engine.get_physics_interpolation_fraction()
	for unit: Unit in units.values():
		unit.position = unit.before.lerp(unit.now, alpha)
	queue_redraw()
	overlay.queue_redraw()


func _restart() -> void:
	effects.clear()
	if script_source == "":
		sim.reset(true)
	else:
		var error := sim.play(script_source)
		if error != "":
			push_error(error)
	_clear_units()
	_sync()


func _step() -> void:
	for e in effects:
		e.left -= 1
	effects = effects.filter(func(e): return e.left > 0)
	for team in hit_ticks.size():
		hit_ticks[team] = maxi(hit_ticks[team] - 1, 0)
	sim.step()
	_sync()


func _clear_units() -> void:
	for unit: Unit in units.values():
		unit.queue_free()
	units.clear()


## 見える状態をノードに写す。見えなくなったユニットのノードは消す
func _sync() -> void:
	view = sim.view()
	var rows: PackedInt32Array = view.units
	var seen: Dictionary[int, bool] = {}
	for i in range(0, rows.size(), SkirmishSim.UNIT_STRIDE):
		var id := rows[i]
		var at := Vector2(rows[i + 3], rows[i + 4])
		seen[id] = true
		var unit: Unit = units.get(id)
		if unit == null:
			unit = Unit.new()
			unit.team = rows[i + 1]
			unit.kind = rows[i + 2]
			unit.color = COLORS[unit.team]
			unit.max_hp = field.kinds[unit.kind].hp
			unit.now = at
			units[id] = unit
			layer.add_child(unit)
		unit.sync(at, rows[i + 5])
		unit.goal = Vector2(rows[i + 7], rows[i + 8]) if rows[i + 6] != 0 else at
	for id: int in units.keys():
		if not seen.has(id):
			units[id].queue_free()
			units.erase(id)
	_sync_fog()


func _sync_fog() -> void:
	var data := sim.fog()
	if data.is_empty():
		fog_texture = null
		return
	var image := Image.create_from_data(field.fog.x, field.fog.y, false, Image.FORMAT_LA8, data)
	if fog_texture == null:
		fog_texture = ImageTexture.create_from_image(image)
	else:
		fog_texture.update(image)


## 演出は出来事から作る。位置は、出来事の前に見えていたノードから取る(見えていなかったものは描かない)
func _on_rule_event(kind: StringName, data: Dictionary) -> void:
	match kind:
		&"Attacked":
			if units.has(data.attacker) and units.has(data.target):
				effects.append({
					"from": units[data.attacker].now, "to": units[data.target].now, "left": ATTACK_TICKS,
				})
		&"Died":
			if units.has(data.unit):
				effects.append({
					"at": units[data.unit].now, "color": COLORS[data.team], "left": DEATH_TICKS,
				})
		&"BaseHit":
			hit_ticks[data.team] = HIT_TICKS


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo:
		_on_key(event.keycode)
	elif event is InputEventMouseButton and script_source == "":
		_on_mouse(event)


func _on_key(key: Key) -> void:
	match key:
		KEY_SPACE:
			paused = not paused
		KEY_R:
			_restart()
		KEY_V:
			sim.set_viewer(VIEWERS[(VIEWERS.find(sim.viewer()) + 1) % VIEWERS.size()])
			_clear_units()
			_sync()
		KEY_S:
			for id in _selected():
				_submit("stop %s u%d" % [ME, id])
		KEY_1, KEY_2, KEY_3:
			_submit("train %s %s" % [ME, field.kinds[key - KEY_1].name])


func _on_mouse(event: InputEventMouseButton) -> void:
	var at := layer.to_local(event.position)
	if event.button_index == MOUSE_BUTTON_LEFT and event.pressed:
		drag_from = at
	elif event.button_index == MOUSE_BUTTON_LEFT and drag_from != Vector2.INF:
		_select(Rect2(drag_from, Vector2.ZERO).expand(at), event.shift_pressed)
		drag_from = Vector2.INF
	elif event.button_index == MOUSE_BUTTON_RIGHT and event.pressed:
		var order := "attack" if Input.is_key_pressed(KEY_A) else "move"
		for id in _selected():
			_submit("%s %s u%d %d %d" % [order, ME, id, roundi(at.x), roundi(at.y)])


## コマンドは意図だけを伝える。できるかどうかはルールが決め、だめなら Ignored の出来事になる
func _submit(line: String) -> void:
	if script_source != "":
		return
	var error := sim.submit(line)
	if error != "":
		push_error(error)


func _selected() -> Array:
	return units.keys().filter(func(id): return units[id].selected)


## 枠の中の自分のユニットを選ぶ。クリックなら近くの1体
func _select(area: Rect2, add: bool) -> void:
	var mine := units.values().filter(func(u): return field.teams[u.team] == ME)
	if not add:
		for unit: Unit in mine:
			unit.selected = false
	if area.size.length() >= 4.0:
		for unit: Unit in mine:
			if area.has_point(unit.position):
				unit.selected = true
		return
	var nearest: Unit = null
	var best := Unit.RADIUS * 2
	for unit: Unit in mine:
		var distance := unit.position.distance_to(area.position)
		if distance <= best:
			best = distance
			nearest = unit
	if nearest != null:
		nearest.selected = true


func _take_shot() -> void:
	set_physics_process(false)
	while sim.tick() < shot_tick:
		_step()
	paused = true
	await get_tree().process_frame
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(shot_path)
	get_tree().quit()


## ユニットより下: 地面・霧・拠点・行き先
func _draw() -> void:
	draw_set_transform(layer.position)
	var size := Vector2(field.size)
	draw_rect(Rect2(Vector2.ZERO, size), GROUND)
	for x in range(0, field.size.x + 1, 80):
		draw_line(Vector2(x, 0), Vector2(x, size.y), GRID)
	for y in range(0, field.size.y + 1, 80):
		draw_line(Vector2(0, y), Vector2(size.x, y), GRID)
	if fog_texture != null:
		draw_texture_rect(fog_texture, Rect2(Vector2.ZERO, size), false, FOG)
	for team in field.bases.size():
		var half: Vector2 = Vector2.ONE * field.base_radius
		var corner: Vector2 = field.bases[team] - half
		draw_rect(Rect2(corner, half * 2), Color.WHITE if hit_ticks[team] > 0 else COLORS[team])
		var bar := Rect2(corner - Vector2(0, 8), Vector2(half.x * 2, 4))
		draw_rect(bar, Color(0, 0, 0, 0.6))
		bar.size.x *= float(view.bases[team].hp) / field.base_hp
		draw_rect(bar, Color.LIGHT_GREEN)
	for unit: Unit in units.values():
		if unit.goal != unit.now:
			draw_line(unit.position, unit.goal, Color(unit.color, 0.25))


## ユニットより上: 演出・選択の枠・文字
func _draw_overlay() -> void:
	overlay.draw_set_transform(layer.position)
	for e in effects:
		if e.has("to"):
			overlay.draw_line(e.from, e.to, Color(1.0, 0.95, 0.6, float(e.left) / ATTACK_TICKS), 2.0)
		else:
			var t: float = 1.0 - float(e.left) / DEATH_TICKS
			overlay.draw_arc(e.at, Unit.RADIUS * (1 + t * 3), 0, TAU, 24, Color(e.color, 1 - t), 2.0)
	if drag_from != Vector2.INF:
		overlay.draw_rect(Rect2(drag_from, Vector2.ZERO).expand(layer.get_local_mouse_position()), Color.WHITE, false)
	overlay.draw_set_transform(Vector2.ZERO)
	_draw_text(26, 20, "tick %5d   view: %s   %s%s" % [
		sim.tick(), sim.viewer(), view.result, "   [PAUSED]" if paused and shot_tick < 0 else "",
	])
	var texts: Array = range(field.teams.size()).map(_base_text)
	_draw_text(50, 16, "     ".join(texts))
	if script_source == "":
		_draw_text(720, 14, "drag: select  right: move  A+right: attack  S: stop  1/2/3: train  V: view  Space: pause  R: restart")


func _draw_text(y: float, size: int, text: String) -> void:
	overlay.draw_string(ThemeDB.fallback_font, Vector2(12, y), text, HORIZONTAL_ALIGNMENT_LEFT, -1, size)


## 拠点の体力と、見えるならお金と生産の列
func _base_text(team: int) -> String:
	var base: Dictionary = view.bases[team]
	var text := "%s base %d" % [field.teams[team], base.hp]
	if base.has("money"):
		text += "  gold %d" % base.money
	if base.has("queue") and not base.queue.is_empty():
		var names := Array(base.queue).map(func(kind): return field.kinds[kind].name)
		text += "  [%s] %d/%d" % [" ".join(names), base.progress, field.kinds[base.queue[0]].build]
	return text
