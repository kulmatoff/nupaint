extends SceneTree
func _initialize(): run.call_deferred()

func settle():
    for i in 4:await process_frame

func drag(a,b,ctrl=false):
    var down=InputEventMouseButton.new()
    down.ctrl_pressed=ctrl
    down.position=a
    down.button_index=1
    down.pressed=true
    root.push_input(down,true)
    var move=InputEventMouseMotion.new()
    move.ctrl_pressed=ctrl
    move.position=b
    move.relative=b-a
    move.button_mask=1
    root.push_input(move,true)
    var up=InputEventMouseButton.new()
    up.position=b
    up.button_index=1
    root.push_input(up,true)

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
    await settle()
    var c=main.get_node("%PaintCanvas")
    c.new_document(480,260,false)
    var d=c.document
    var art=main.get_node("ProjectBar/ToolsMenu").studio.artwork
    await settle()
    for cancel in [true,false]:
        art.start(0)
        art.points=[Vector2(45,60),Vector2(155,160)]
        art._finish()
        await settle()
        assert(c.transforming_shape())
        if cancel:
            for size in [Vector2i(960,600),Vector2i(1280,800)]:
                root.size=size
                main.get_node("%FoldSidebar").pressed.emit()
                await settle()
                var panel=art.panel.get_global_rect()
                assert(panel.size.y>60 and Rect2(Vector2.ZERO,size).encloses(panel))
                for sibling in art.panel.get_parent().get_children():
                    if sibling!=art.panel and sibling.visible:
                        assert(not panel.intersects(sibling.get_global_rect()))
        key(KEY_ESCAPE if cancel else KEY_ENTER)
        await settle()
        assert(not c.transforming_shape() and d.layer_count()==(1 if cancel else 2))
    var source=d.layer_source()
    var pixels=d.active_pixels()
    var original=d.flatten()
    var bounds=Image.create_from_data(480,260,false,Image.FORMAT_RGBA8,pixels).get_used_rect()
    for dest in [Vector2(100,110),Vector2(214,214)]:
        key(KEY_T,true)
        await settle()
        assert(c.transforming_shape())
        var corner=c.shape_point(bounds.end,false)
        drag(c.screen_point(corner),c.screen_point(dest))
        key(KEY_ENTER)
        await settle()
        assert(d.layer_source()==source and d.active_pixels()==pixels)
        assert(d.flatten()!=original)
        check_width(d)
        assert(d.projected_point(bounds.end).distance_to(dest)<3)
    var affine=d.flatten()
    key(KEY_T,true)
    await settle()
    drag(c.screen_point(c.shape_point(bounds.end,false)),c.screen_point(Vector2(180,191)),true)
    key(KEY_ENTER)
    await settle()
    check_width(d)
    var visible=d.flatten()
    assert(visible!=affine and d.active_pixels()==pixels and d.layer_source()==source)
    assert(d.projected_point(bounds.position).distance_to(bounds.position)<1)
    assert(d.projected_point(bounds.end).distance_to(Vector2(180,191))<1)
    main.save_project("/tmp/shape-transform.gdpaint")
    await settle()
    main.close_project()
    await settle()
    main.open_project("/tmp/shape-transform.gdpaint")
    await settle()
    d=c.document
    assert(d.flatten()==visible and d.layer_source()==source)
    main.layer_command(15)
    assert(d.layer_source().is_empty() and d.flatten()==visible and d.active_pixels()==visible)
    c.undo()
    assert(d.layer_source()==source and d.flatten()==visible)
    print("SHAPE TRANSFORM PASS")
    quit()

func check_width(d):
    var image=Image.create_from_data(480,260,false,Image.FORMAT_RGBA8,d.flatten())
    var coverage=0.0
    for y in 95:coverage+=image.get_pixel(75,y).a
    assert(absf(coverage-3.0)<0.1,str(coverage))
