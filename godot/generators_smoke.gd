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
    var t=main.get_node("%Timeline")
    assert(t.fold.get_parent()==main)
    var gen=main.get_node("Generators")
    c.new_document(128,96,false)
    await settle()
    var text=main.get_node("Tools/TextTool")
    var shape=main.get_node("Tools/ShapeTool")
    text.pressed.emit()
    assert(text.button_pressed and not main.get_node("%Brush").button_pressed)
    shape.get_popup().index_pressed.emit(1)
    assert(shape.modulate!=Color.WHITE and not text.button_pressed)
    main.select_tool(8)
    assert(shape.modulate==Color.WHITE and not c.has_meta("art_active"))
    var a=c.screen_point(Vector2(40,-4))
    print("Selection ",a," to ",c.screen_point(Vector2(10,20)))
    drag(a,c.screen_point(Vector2(10,20)))
    c.finish_interaction()
    var mask=c.selection_alpha()
    assert(mask.size()==128*96 and mask[15]==255 and mask[50]==0)
    main.select_tool(31)
    main.select_tool(1)
    var im=Image.create_empty(128,96,false,Image.FORMAT_RGBA8)
    im.fill_rect(Rect2i(20,20,80,50),Color.RED)
    im.set_pixel(110,60,Color.RED)
    d.begin_action()
    d.set_layer_pixels(im.get_data())
    d.commit_action()
    c.reload_document()
    var color=c.brush_color
    for down in [true,false]:
        var click=InputEventMouseButton.new()
        click.position=c.screen_point(Vector2(40,40))
        click.button_index=MOUSE_BUTTON_RIGHT
        click.pressed=down
        root.push_input(click,true)
    c.finish_interaction()
    assert(d.active_pixels()[(40*128+40)*4+3]==0)
    assert(d.active_pixels()[(60*128+110)*4+3]==255 and color==c.brush_color)
    c.undo()
    assert(d.active_pixels()==im.get_data())
    main.select_tool(0)
    main.layer_command(14)
    main.layer_command(5)
    drag(c.screen_point(Vector2(65.5,20)),c.screen_point(Vector2(78.5,34)),true)
    key(KEY_ENTER)
    var pose=d.timeline_info()[3]
    print("Skew ",pose)
    assert(pose[5]>12 and pose[7]>12 and abs(pose[6])<0.01 and abs(pose[9])<0.01)
    print("GESTURES PASS")
    main.get_node("ProjectBar/ToolsMenu").get_popup().id_pressed.emit(72)
    await settle()
    assert(gen.pages.size()==3 and gen.fields.amount is DragField)
    gen.playing.button_pressed=false
    for i in 4:
        gen._change(i,"preset")
        await settle()
        var p=gen._pixels(gen.dims,0.15)
        assert(p.size()==128*96*4 and p!=gen._pixels(gen.dims,0.4))
        assert(p==gen._pixels(gen.dims,0.15))
        if i>=2:
            assert(gen.fields.turbulence is DragField and gen.fields.glow is DragField)
            var click=InputEventMouseButton.new()
            click.position=gen.preview.size*0.5
            click.button_mask=MOUSE_BUTTON_MASK_LEFT
            gen._move_emitter(click)
            assert(gen.settings.x==50 and gen.settings.y==50)
            gen.fields.opacity.value=0
            var clear=PackedByteArray()
            clear.resize(p.size())
            assert(gen._pixels(gen.dims,0.15)==clear)
            gen.fields.opacity.value=100
    gen.fields.repeat.button_pressed=false
    assert(gen._pixels(gen.dims,2.0).count(0)==128*96*4)
    gen.fields.repeat.button_pressed=true
    gen._apply()
    await settle()
    assert(d.layer_source().begins_with("P"))
    var start=d.flatten()
    t.seek(7)
    var later=d.flatten()
    assert(start!=later)
    var snap=d.timeline_snapshot()
    snap.timeline_seek(0)
    assert(snap.flatten()==start)
    main.layer_command(14)
    await settle()
    assert(gen.settings.preset==3)
    gen._close()
    await settle()
    main.layer_command(56)
    assert(d.timeline_info()[0].size()==d.timeline_time().y and d.layer_source()=="")
    t.seek(0)
    assert(d.flatten()==start)
    t.seek(7)
    assert(d.flatten()==later)
    c.undo()
    assert(d.layer_source().begins_with("P"))
    for size in [Vector2i(600,480),Vector2i(960,600),Vector2i(1280,800)]:
        root.size=size
        await settle()
        gen.open("P")
        gen._change(2,"preset")
        await settle()
        print("Particle settings ",gen.dialog.size," in ",size)
        assert(gen.dialog.size.x<=size.x and gen.dialog.size.y<=size.y)
        assert(gen.preview.size.y>=100)
        gen._close()
        await settle()
    print("PARTICLES PASS")
    gen.open("N")
    await settle()
    var frequency=gen.fields.frequency
    assert(frequency is DragField and frequency.precision==4)
    assert(gen.fields.seed is DragField and gen.fields.seed.precision==0)
    var point=frequency.get_global_rect().get_center()
    var mouse=InputEventMouseButton.new()
    mouse.position=point
    mouse.button_index=MOUSE_BUTTON_LEFT
    mouse.pressed=true
    gen.dialog.push_input(mouse,true)
    var motion=InputEventMouseMotion.new()
    motion.position=point+Vector2(10,0)
    motion.relative=Vector2(10,0)
    motion.screen_relative=motion.relative
    motion.button_mask=MOUSE_BUTTON_MASK_LEFT
    gen.dialog.push_input(motion,true)
    mouse.pressed=false
    gen.dialog.push_input(mouse,true)
    assert(is_equal_approx(gen.settings.frequency,0.016))
    mouse.double_click=true
    mouse.pressed=true
    gen.dialog.push_input(mouse,true)
    mouse.pressed=false
    gen.dialog.push_input(mouse,true)
    await settle()
    assert(frequency.is_editing())
    frequency.submit_text("0.0123")
    assert(is_equal_approx(gen.settings.frequency,0.0123))
    var hashes=[]
    for i in 6:
        gen._change(i,"noise_type")
        await settle()
        var pixels=gen._pixels(gen.dims,0)
        assert(pixels.size()==128*96*4 and hash(pixels) not in hashes)
        hashes.append(hash(pixels))
    gen._change(true,"domain_warp_enabled")
    gen._change(true,"seamless")
    await settle()
    gen._apply()
    await settle()
    assert(d.layer_source().begins_with("N"))
    main.save_project("/tmp/generators.gdpaint")
    await settle()
    main.close_project()
    await settle()
    main.open_project("/tmp/generators.gdpaint")
    await settle()
    main.layer_command(14)
    await settle()
    assert(gen.settings.domain_warp_enabled and gen.settings.seamless)
    assert(gen.fields.domain_warp_frequency is DragField and is_equal_approx(gen.settings.frequency,0.0123))
    assert(gen._pixels(gen.dims,0)==d.active_pixels())
    gen._close()
    print("NOISE PASS")
    quit()
func key(code,ctrl=false):
    for pressed in [true,false]:
        var e=InputEventKey.new()
        e.keycode=code
        e.ctrl_pressed=ctrl
        e.pressed=pressed
        root.push_input(e,true)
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
