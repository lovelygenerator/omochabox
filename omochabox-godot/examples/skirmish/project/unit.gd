extends Node2D
## ユニット1体の表示。状態の写しで、位置と体力は main.gd が毎ティック書き換える。

const RADIUS := 7.0

var team := 0
var kind := 0
var max_hp := 1
var hp := 0
var goal := Vector2.ZERO
## 前ティックと今ティックの位置(間を補間して描く)
var before := Vector2.ZERO
var now := Vector2.ZERO
var color := Color.WHITE
var selected := false:
	set(value):
		selected = value
		queue_redraw()


## 今ティックの位置と体力にする。
func sync(at: Vector2, new_hp: int) -> void:
	before = now
	now = at
	if hp != new_hp:
		hp = new_hp
		queue_redraw()


## 種類ごとの形: 歩兵 = 四角・弓兵 = 三角・騎兵 = 丸
func _draw() -> void:
	var r := RADIUS
	match kind:
		0:
			draw_rect(Rect2(-r, -r, r * 2, r * 2), color)
		1:
			draw_colored_polygon([Vector2(0, -r - 1), Vector2(-r, r), Vector2(r, r)], color)
		2:
			draw_circle(Vector2.ZERO, r, color)
	draw_rect(Rect2(-r, -r - 6, r * 2, 3), Color(0, 0, 0, 0.6))
	draw_rect(Rect2(-r, -r - 6, r * 2 * hp / max_hp, 3), Color.LIGHT_GREEN)
	if selected:
		draw_arc(Vector2.ZERO, r + 4, 0, TAU, 24, Color.WHITE, 2.0)
