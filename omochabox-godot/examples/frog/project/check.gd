extends SceneTree
## 台本を画面なしで流し、出来事と最後の状態のハッシュを1行ずつ出す(tests/godot.rs が Rust 版と比べる)。
## 使い方: godot --headless --path . --script check.gd -- <最後のコマンドの後に進めるティック> <台本>...

func _init() -> void:
	# 画面のスクリプトも読み込めるか(誤りがあれば ERROR が出て、テストが落ちる)
	load("res://main.gd")
	var args := OS.get_cmdline_user_args()
	for path in args.slice(1):
		var sim := FrogSim.new()
		sim.rule_event.connect(func(kind, _data): print("event ", sim.tick(), " ", kind))
		print("scenario ", path.get_file())
		var error := sim.play(FileAccess.get_file_as_string(path))
		if error != "":
			print("error ", error)
		while sim.playing():
			sim.step()
		for i in int(args[0]):
			sim.step()
		print("end ", sim.tick(), " ", sim.view().score, " ", sim.state_hash())
		sim.free()
	quit()
