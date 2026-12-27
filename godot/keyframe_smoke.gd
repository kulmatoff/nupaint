extends SceneTree
func _initialize():run.call_deferred()
func key(code,ctrl=false):
    for pressed in [true,false]:
        var e=InputEventKey.new()
        e.keycode=code
        e.ctrl_pressed=ctrl
        e.pressed=pressed
        root.push_input(e,true)
func run():
    root.size=Vector2i(1280,800)
    var main=load("res://scenes/main.tscn").instantiate()
    root.add_child(main)
    var canvas=main.get_node("%PaintCanvas")
    var t=main.get_node("%Timeline")
    t._toggle()
    for i in 6:await process_frame
    canvas.document.set_layer_region(Rect2i(400,300,1,1),PackedByteArray([255,0,0,255]))
    canvas.reload_document()
    for spin in [t.current,t.fps,t.length_field]+t.fields:
        for point in [spin.get_global_rect().get_center(),spin.global_position+Vector2(spin.size.x-5,6)]:
            for down in [true,false]:
                var m=InputEventMouseButton.new()
                m.button_index=1
                m.pressed=down
                m.position=point
                root.push_input(m,true)
            await process_frame
            assert(not root.gui_get_focus_owner() is LineEdit)
            key(KEY_T,true)
            assert(canvas.transforming())
            key(KEY_ENTER)
            assert(not canvas.transforming())
    var double=InputEventMouseButton.new()
    double.position=t.fps.get_global_rect().get_center()
    double.button_index=1
    double.pressed=true
    double.double_click=true
    root.push_input(double,true)
    double.pressed=false
    root.push_input(double,true)
    await settle()
    assert(root.gui_get_focus_owner() is LineEdit)
    root.gui_get_focus_owner().text="18"
    key(KEY_T,true)
    assert(canvas.transforming() and t.fps.value==18)
    key(KEY_ENTER)
    assert(not canvas.transforming())
    print("FOCUS PASS")
    var tips=main.find_child("BrushTips",true,false)
    assert(tips.item_count==4)
    assert([tips.get_item_text(0),tips.get_item_text(1),tips.get_item_text(2),tips.get_item_text(3)]==["Round","Airbrush","Pencil","Pressure Ink"])
    var hashes=[]
    for i in tips.item_count:
        canvas.new_document(200,120,false)
        tips.select(i)
        tips.item_selected.emit(i)
        canvas.brush_size=18
        drag(canvas.screen_point(Vector2(50,60)),canvas.screen_point(Vector2(150,60)))
        canvas.finish_interaction()
        var pixels=canvas.document.active_pixels()
        var image=Image.create_from_data(200,120,false,Image.FORMAT_RGBA8,pixels)
        assert(image.get_used_rect().size.x>75 and hash(pixels) not in hashes)
        hashes.append(hash(pixels))
    canvas.new_document(200,120,false)
    var start=canvas.screen_point(Vector2(24,60))
    var press=InputEventMouseButton.new()
    press.position=start
    press.button_index=1
    press.pressed=true
    root.push_input(press,true)
    for x in range(28,177,4):
        var motion=InputEventMouseMotion.new()
        motion.position=canvas.screen_point(Vector2(x,60))
        motion.relative=motion.position-start
        start=motion.position
        motion.button_mask=1
        motion.ctrl_pressed=x<100
        motion.shift_pressed=x>=100
        root.push_input(motion,true)
    var release=InputEventMouseButton.new()
    release.position=start
    release.button_index=1
    root.push_input(release,true)
    canvas.finish_interaction()
    var ink=Image.create_from_data(200,120,false,Image.FORMAT_RGBA8,canvas.document.active_pixels())
    var thick=ink.get_region(Rect2i(88,0,1,120)).get_used_rect().size.y
    var thin=ink.get_region(Rect2i(160,0,1,120)).get_used_rect().size.y
    print("Pressure Ink Ctrl / Shift widths ",thick," / ",thin)
    assert(thick>=16 and thin>0 and thin<=6)
    tips.select(0)
    tips.item_selected.emit(0)
    print("BRUSH PRESETS PASS")
    canvas.new_document(200,120,false)
    var d=canvas.document
    var im=Image.create_empty(200,120,false,Image.FORMAT_RGBA8)
    im.fill_rect(Rect2i(40,30,70,60),Color.RED)
    d.set_layer_pixels(im.get_data())
    main.layer_command(14)
    assert(d.layer_source()=="O")
    canvas.reload_document()
    await settle()
    key(KEY_T,true)
    drag(canvas.screen_point(Vector2(40,30)),canvas.screen_point(Vector2(60,40)),true)
    key(KEY_ENTER)
    assert(d.timeline_info()[3][5]>10)
    var projected=d.flatten()
    key(KEY_T,true)
    var right=InputEventMouseButton.new()
    right.position=canvas.screen_point(Vector2(85,60))
    right.button_index=MOUSE_BUTTON_RIGHT
    right.pressed=true
    root.push_input(right,true)
    await settle()
    assert(t.context.visible)
    t.context.hide()
    t.context.id_pressed.emit(0)
    key(KEY_ENTER)
    assert(d.timeline_info()[3][5]==0 and d.flatten()==im.get_data())
    canvas.undo()
    assert(d.flatten()==projected)
    t._context_action(1)
    assert(not t.perspective.button_pressed and d.flatten()==projected)
    t._context_action(1)
    main.select_tool(0)
    canvas.brush_color=Color.BLUE
    var p=canvas.screen_point(Vector2(80,60))
    drag(p,p)
    canvas.finish_interaction()
    assert(d.active_pixels()==im.get_data() and d.flatten()==projected)
    main.layer_command(15)
    assert(d.layer_source()=="" and d.active_pixels()==projected)
    drag(p,p)
    canvas.finish_interaction()
    assert(d.layer_count()==1 and d.selected_layer()==0 and d.active_pixels()!=im.get_data())
    var rendered=d.flatten()
    assert(rendered[4*(60*200+80)+2]==255)
    for j in 200*120:rendered[j*4+3]=255 if rendered[j*4+2]>128 else 0
    var marks=Image.create_from_data(200,120,false,Image.FORMAT_RGBA8,rendered).get_used_rect()
    assert(abs(marks.size.x-marks.size.y)<=1 and marks.get_center().distance_to(Vector2i(80,60))<2.)
    canvas.undo()
    assert(d.layer_count()==1 and d.flatten()==projected)
    main.select_tool(6)
    drag(p,p)
    canvas.finish_interaction()
    assert(d.layer_count()==1 and d.flatten()[4*(60*200+80)+3]==0)
    canvas.undo()
    assert(d.flatten()==projected)
    main.select_tool(0)
    print("PERSPECTIVE PASS")
    t.seek(0)
    t.edit("key")
    t.edit("opacity")
    t.seek(10)
    t.edit("pose",0,PackedFloat32Array([60,0,1,1,0]))
    t._opacity(50)
    for curve in range(3,47):
        t.seek(0)
        t.edit("ease",curve,PackedFloat32Array([1]))
        t.seek(3)
        var expected=Tween.interpolate_value(0.,60.,0.3,1.,1+(curve-3)/4,(curve-3)%4)
        assert(abs(d.timeline_info()[3][0]-expected)<0.001)
        assert(is_equal_approx(d.layer_opacity(),0.85))
    print("TWEEN PASS")
    t.seek(0)
    var fx=main.get_node("%Shaders")
    main.layer_command(9)
    await settle()
    for cb in fx.find_children("*","CheckBox",true,false):
        if cb.text=="Pixelize":cb.button_pressed=true
    var diamond=fx.find_child("Key8",true,false)
    var field=diamond.get_parent().get_child(1)
    field.value=4
    diamond.pressed.emit()
    assert(diamond.text=="◆")
    fx.hide()
    await settle()
    assert(d.timeline_channels().size()==1)
    t.seek(10)
    main.layer_command(9)
    await settle()
    field.value=24
    await settle()
    fx.hide()
    await settle()
    t.seek(5)
    assert(d.shader_settings(false)[0]==14)
    assert(t.shader_keys==PackedInt32Array([0,10]))
    t.seek(0)
    t.edit("ease",2,PackedFloat32Array([8]))
    t.seek(5)
    assert(d.shader_settings(false)[0]==4)
    main.save_project("/tmp/test-keyframed.gdpaint")
    await settle()
    main.close_project()
    await settle()
    main.open_project("/tmp/test-keyframed.gdpaint")
    await settle()
    t.seek(0)
    assert(d.key_curve(1)==46 and d.key_curve(8)==2)
    t.seek(10)
    assert(d.shader_settings(false)[0]==24)
    print("SHADER KEY PASS")
    quit()
func settle():
    for i in 5:await process_frame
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
