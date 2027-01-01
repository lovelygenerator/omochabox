extends SceneTree
## 台本を画面なしで流し、見る人に見えた出来事・見えるユニットの数・最後の状態のハッシュを1行ずつ出す
## (tests/godot.rs が Rust 版と比べる)。
## 使い方: godot --headless --path . --script check.gd -- <最後のコマンドの後に進めるティック> <台本>...

func _init() -> void:
	# 画面のスクリプトも読み込めるか(誤りがあれば ERROR が出て、テストが落ちる)
	load("res://main.gd")
	var args := OS.get_cmdline_user_args()
	for path in args.slice(1):
		var sim := SkirmishSim.new()
		sim.rule_event.connect(func(kind, _data): print("event ", sim.tick(), " ", kind))
		print("scenario ", path.get_file())
		var error := sim.play(FileAccess.get_file_as_string(path))
		if error != "":
			print("error ", error)
		while sim.playing():
			sim.step()
		for i in int(args[0]):
			sim.step()
		var units: int = sim.view().units.size() / SkirmishSim.UNIT_STRIDE
		print("end ", sim.tick(), " ", sim.viewer(), " ", units, " ", sim.state_hash())
		sim.free()
	quit()
