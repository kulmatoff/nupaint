extends SceneTree

func _initialize(): run.call_deferred()

func settle():
    for i in 5: await process_frame

func run():
    root.size = Vector2i(1280,800)
    var main = load("res://scenes/main.tscn").instantiate()
    root.add_child(main)
    await settle()
    var canvas = main.get_node("%PaintCanvas")
    var fx = main.get_node("%Shaders")
    var pages = fx.find_children("*","TabBar",true,false)[0]
    var grid = fx.find_child("ShaderOrder",true,false)
    canvas.new_document(64,32,true)
    var doc = canvas.document
    var white = PackedByteArray()
    white.resize(64*32*4)
    white.fill(255)
    doc.set_layer_pixels(white)
    doc.timeline_edit("length",9,[])
    doc.timeline_seek(0)
    fx.edit_shaders(false,"Layer")
    pages.current_tab = 1
    await settle()
    for effect in ["Gradient","Invert"]:
        var toggle = fx.find_children("*","CheckBox",true,false).filter(func(b):return b.text==effect)[0]
        assert(toggle.is_visible_in_tree())
        toggle.button_pressed = true
        await settle()
    var props = doc.timeline_properties().filter(func(p):return p[0]>=208)
    assert(props.size()==8)
    assert(props[4][3] and props[5][3] and not props[7][3])
    assert(doc.flatten()[0]==0)
    pages.current_tab = 2
    await settle()
    assert("Gradient" in grid.get_child(1).text)
    var mouse = InputEventMouseButton.new()
    mouse.button_index = 1
    mouse.pressed = true
    fx._order_input(mouse,1)
    var move = InputEventMouseMotion.new()
    move.button_mask = 1
    move.position = grid.get_child(0).get_global_rect().get_center()-grid.get_child(1).global_position
    fx._order_input(move,1)
    mouse.pressed = false
    fx._order_input(mouse,1)
    await settle()
    assert("Gradient" in grid.get_child(0).text and doc.flatten()[0]==255)
    print("GRADIENT ORDER PASS")
    pages.current_tab = 1
    var key = fx.find_child("Key215",true,false)
    key.pressed.emit()
    await settle()
    fx.hide()
    await settle()
    doc.timeline_seek(8)
    fx.edit_shaders(false,"Layer")
    await settle()
    key.get_parent().find_children("*","DragField",true,false)[0].value = 0
    await settle()
    fx.hide()
    await settle()
    assert(doc.flatten()[0]==0)
    doc.timeline_seek(0)
    assert(doc.flatten()[0]==255)
    doc.timeline_seek(4)
    var mid = doc.flatten()[0]
    assert(mid>0 and mid<255)
    var path = "/tmp/gdpaint-gradient-timeline.gdpaint"
    main.save_project(path)
    main.close_project()
    main.open_project(path)
    await settle()
    assert(canvas.document.flatten()[0]==mid)
    canvas.document.timeline_seek(8)
    assert(canvas.document.flatten()[0]==0)
    print("GRADIENT KEYFRAMES AND REOPEN PASS")
    quit()
