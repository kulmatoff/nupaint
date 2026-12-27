extends SceneTree
func _initialize(): run.call_deferred()
func ctrl(code,shift=false,alt=false):
    for down in [true,false]:
        var e=InputEventKey.new()
        e.ctrl_pressed=true
        e.alt_pressed=alt
        e.shift_pressed=shift
        e.keycode=code
        e.pressed=down
        root.push_input(e,true)
func mouse(p,button,down):
    var e=InputEventMouseButton.new()
    e.position=p
    e.global_position=p
    e.button_index=button
    e.pressed=down
    root.push_input(e,true)
func drag(a,b,snap=false):
    mouse(a,1,true)
    var e=InputEventMouseMotion.new()
    e.position=b
    e.relative=b-a
    e.button_mask=1
    e.shift_pressed=snap
    root.push_input(e,true)
    mouse(b,1,false)
func settle():
    for i in 5:await process_frame
func run():
    root.size=Vector2i(1280,800)
    var main=load("res://scenes/main.tscn").instantiate()
    root.add_child(main)
    await settle()
    var c=main.get_node("%PaintCanvas")
    var doc=c.document
    var tools=main.get_node("ProjectBar/ToolsMenu")
    c.new_document(200,200,false)
    await settle()
    var file=main.get_node("%FileMenu").get_popup()
    assert(file.get_item_index(70)<0)
    tools._checks()
    tools._action(0)
    var center=c.size/2+Vector2(-130,0)
    var s=c.screen_point(Vector2.RIGHT).distance_to(c.screen_point(Vector2.ZERO))
    var p=center+Vector2(-50,20)*s
    mouse(p,1,true)
    mouse(p,1,false)
    await settle()
    var art=doc.active_pixels()
    var left=0
    var right=0
    for i in 40000:
        if art[i*4+3]>0:
            if i%200<100: left+=1
            else: right+=1
    print("Mirrored pixels ", left, " ",right)
    assert(left>0 and right>0)
    main.select_tool(8)
    drag(p-Vector2(17,17)*s,p+Vector2(17,17)*s)
    ctrl(KEY_J)
    var mirrored=doc.active_pixels()
    assert(mirrored[(120*200+50)*4+3]>0 and mirrored[(120*200+150)*4+3]>0)
    c.undo()
    ctrl(KEY_D)
    main.select_tool(0)
    drag(center,center+Vector2(60,30))
    var settings=c.symmetry_settings()
    assert(settings[1].distance_to(Vector2(100,100))>10)
    var moved=center+Vector2(60,30)
    drag(moved-Vector2(0,130),moved+Vector2(100,-90),true)
    assert(is_equal_approx(c.symmetry_settings()[2],45.0))
    c.set_symmetry(true,Vector2(100,100),0)
    tools._action(2)
    tools._side(2)
    assert(c.symmetry_settings()[3]==251)
    var fx=main.get_node("%Shaders")
    main.layer_command(9)
    await settle()
    var toggles=fx.find_children("*","CheckBox",true,false).filter(func(t):return t.get_parent().get_parent().name=="ShaderBody")
    var pages=fx.find_children("*","TabBar",true,false)[0]
    assert(toggles.size()>=27)
    for toggle in toggles:
        assert(not toggle.get_parent().get_parent().get_child(toggle.get_parent().get_index()+1).visible)
    for i in 18:
        pages.current_tab=1 if i in range(8,18) else 0
        var toggle=toggles[i+2]
        toggle.button_pressed=true
        var body=toggle.get_parent().get_parent().get_child(toggle.get_parent().get_index()+1)
        assert(body.visible)
        assert(doc.flatten().size()==160000)
        if i==0:assert(body.find_children("*","PaintColorSwatch",true,false).size()>0)
        toggle.button_pressed=false
    pages.current_tab=0
    var cube=toggles[4]
    assert(cube.text=="Cube")
    cube.button_pressed=true
    fx.hide()
    await settle()
    var after=doc.flatten()
    main.save_project("/tmp/gdstatic.gdpaint")
    await settle()
    main.close_project()
    await settle()
    main.open_project("/tmp/gdstatic.gdpaint")
    await settle()
    assert(c.symmetry_settings()[3]==251)
    assert(c.document.flatten()==after)
    main.layer_command(9)
    await settle()
    assert(cube.button_pressed)
    for toggle in toggles:
        assert(toggle.get_parent().get_parent().get_child(toggle.get_parent().get_index()+1).visible==(toggle==cube))
    cube.get_parent().get_child(2).pressed.emit()
    await settle()
    assert(c.document.flatten()==after)
    c.undo()
    await settle()
    assert(c.document.filter_settings()[1].size()==6)
    c.new_document(200,200,true)
    await settle()
    var drop=main.get_node("%LabPicker/Options/Eyedropper")
    var event=InputEventMouseButton.new()
    event.pressed=true
    event.button_index=1
    event.position=center+(p-center)/3
    drop.arm_sample()
    await settle()
    assert(drop.get_child(-1).visible)
    drop.capture_input(event)
    await settle()
    assert(main.get_node("%LabPicker").get_selected_color().r>0.98)
    await settle()
    drop.arm_sample()
    await settle()
    var esc=InputEventKey.new()
    esc.pressed=true
    esc.keycode=KEY_ESCAPE
    drop.capture_input(esc)
    await settle()
    assert(drop.get_child_count()==0)
    main.layer_command(9)
    await settle()
    toggles[1].button_pressed=true
    var color_button=fx.find_children("*","PaintColorSwatch",true,false)[0]
    color_button.pressed.emit()
    await settle()
    var nested=color_button.find_children("*","LabPicker",true,false)[0].get_node("Options/Eyedropper")
    nested.arm_sample()
    await settle()
    assert(nested.get_child(-1).visible and color_button.get_node("Popup").visible)
    nested.capture_input(event)
    await settle()
    assert(nested.get_child_count()==0 and color_button.chip.color.r>0.98)
    color_button.get_node("Popup").hide()
    fx.hide()
    print("FEATURES PASS")
    quit()
