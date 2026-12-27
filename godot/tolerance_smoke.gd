extends SceneTree
func _initialize():run.call_deferred()
func settle():
    for i in 5:await process_frame
func run():
    root.size=Vector2i(1280,800)
    var main=load("res://scenes/main.tscn").instantiate()
    root.add_child(main)
    await settle()
    var c=main.get_node("%PaintCanvas")
    var d=c.document
    c.new_document(200,120,false)
    var im=Image.create_empty(200,120,false,Image.FORMAT_RGBA8)
    im.fill(Color.RED)
    im.fill_rect(Rect2i(80,0,40,120),Color.BLUE)
    d.set_layer_pixels(im.get_data())
    c.reload_document()
    await settle()
    var menu=main.get_node("ProjectBar/SelectionMenu").get_popup()
    assert(main.get_node("%SelectMenu").get_popup().item_count==9)
    menu.about_to_popup.emit()
    assert(menu.is_item_disabled(menu.get_item_index(36)))
    menu.id_pressed.emit(30)
    assert(c.selection_alpha().count(255)==24000)
    menu.about_to_popup.emit()
    assert(not menu.is_item_disabled(menu.get_item_index(36)))
    for cmd in [37,38,36,39]:
        var before=c.selection_alpha()
        menu.id_pressed.emit(cmd)
        await settle()
        var dialog
        for child in main.get_node("ProjectBar/ToolsMenu").get_children():
            if child is AcceptDialog and child.visible:dialog=child
        assert(dialog!=null)
        dialog.find_children("*","DragField",true,false)[0].value=2
        dialog.confirmed.emit()
        dialog.hide()
        await settle()
        if cmd==37:assert(c.selection_alpha().count(255)==196*116)
        if cmd==38:assert(c.selection_alpha().count(255)==24000-196*116)
        if cmd==36:assert(c.selection_alpha().count(255)>before.count(255))
        if cmd==39:assert(c.selection_alpha()!=before)
        ctrl(KEY_Z)
        assert(c.selection_alpha()==before)
        if cmd==38:ctrl(KEY_Y)
    menu.id_pressed.emit(31)
    assert(c.selection_alpha().is_empty())
    print("SELECTION MENU PASS")
    c.fill_tolerance=0
    var left=c.screen_point(Vector2(50,60))
    var middle=c.screen_point(Vector2(100,60))
    main.select_tool(12)
    drag(left,left)
    await settle()
    var field=c.get_node("Tolerance")
    assert(field.visible and field.value==0)
    var original=c.selection_alpha()
    assert(original.count(255)==80*120)
    field.value=300
    await settle()
    assert(c.selection_alpha().count(255)==200*120)
    field.value=0
    await settle()
    assert(c.selection_alpha()==original)
    ctrl(KEY_Z)
    assert(c.selection_alpha().is_empty())
    ctrl(KEY_Z,true)
    assert(c.selection_alpha()==original)
    c.clear_layer()
    var painted=d.active_pixels()
    assert(painted!=im.get_data())
    ctrl(KEY_D)
    ctrl(KEY_D)
    assert(c.selection_alpha().is_empty())
    ctrl(KEY_Z)
    assert(c.selection_alpha()==original and d.active_pixels()==painted)
    ctrl(KEY_Z)
    assert(c.selection_alpha()==original and d.active_pixels()==im.get_data())
    ctrl(KEY_Y)
    assert(c.selection_alpha()==original and d.active_pixels()==painted)
    ctrl(KEY_Y)
    assert(c.selection_alpha().is_empty())
    ctrl(KEY_Z)
    ctrl(KEY_Z)
    await settle()
    drag(left,left)
    await settle()
    field=c.get_node("Tolerance")
    field.value=300
    c.finish_interaction()
    ctrl(KEY_Y)
    assert(d.active_pixels()==im.get_data())
    print("SELECTION HISTORY PASS")
    await settle()
    main.select_tool(15)
    drag(left,middle)
    await settle()
    field=c.get_node("Tolerance")
    assert(field.visible and field.value==300)
    field.value=0
    await settle()
    assert(c.selection_alpha().count(255)==120*120)
    for down in [true,false]:
        var key=InputEventKey.new()
        key.keycode=KEY_ESCAPE
        key.pressed=down
        root.push_input(key,true)
    await settle()
    assert(not c.has_node("Tolerance") and c.selection_alpha().count(255)==200*120)
    print("CONNECTED TOLERANCE PASS")
    quit()
func drag(a,b,ctrl=false):
    for down in [true,false]:
        var e=InputEventMouseButton.new()
        e.position=a if down else b
        e.button_index=1
        e.pressed=down
        e.ctrl_pressed=ctrl
        root.push_input(e,true)
        if down:
            var m=InputEventMouseMotion.new()
            m.position=b
            m.relative=b-a
            m.button_mask=1
            m.ctrl_pressed=ctrl
            root.push_input(m,true)
func ctrl(code,shift=false,alt=false):
    for down in [true,false]:
        var e=InputEventKey.new()
        e.ctrl_pressed=true
        e.alt_pressed=alt
        e.shift_pressed=shift
        e.keycode=code
        e.pressed=down
        root.push_input(e,true)
