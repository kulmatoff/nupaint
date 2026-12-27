extends SceneTree
func _initialize(): run.call_deferred()

func settle():
    for i in 4:await process_frame

func drag(a,b):
    var down=InputEventMouseButton.new()
    down.position=a
    down.button_index=1
    down.pressed=true
    root.push_input(down,true)
    var move=InputEventMouseMotion.new()
    move.position=b
    move.relative=b-a
    move.button_mask=1
    root.push_input(move,true)
    var up=InputEventMouseButton.new()
    up.position=b
    up.button_index=1
    root.push_input(up,true)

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
    var fx=main.get_node("%Shaders")
    main.layer_command(9)
    await settle()
    var toggle
    var field
    for button in fx.find_children("*","CheckBox",true,false):
        if button.text=="Transform":toggle=button
    for label in fx.find_children("*","Label",true,false):
        if label.text=="Position X":field=label.get_parent().get_child(1)
    toggle.button_pressed=true
    print("Position range ",field.min_value," to ",field.max_value)
    await settle()
    fx.find_children("*","ScrollContainer",true,false)[0].ensure_control_visible(field)
    await settle()
    var click=InputEventMouseButton.new()
    click.button_index=1
    click.pressed=true
    click.double_click=true
    click.position=field.get_global_rect().get_center()
    fx.push_input(click,true)
    await settle()
    print("Typing ",field.is_editing()," ",field.get_global_rect())
    assert(field.is_editing())
    var editor=field.get_child(0)
    editor.select_all()
    for k in [KEY_MINUS,KEY_2,KEY_5,KEY_ENTER]:
        var event=InputEventKey.new()
        event.pressed=true
        event.keycode=k
        event.unicode=k if k!=KEY_ENTER else 13
        fx.push_input(event,true)
    await settle()
    print("Position entered ",field.value," document ",d.filter_settings()[1])
    assert(field.value==-25)
    toggle.button_pressed=false
    fx.hide()
    await settle()
    var before=d.active_pixels()
    for b in main.get_node("Tools").get_children():
        if b is Button and b.text=="Text":b.pressed.emit()
    assert(art.tool==4)
    drag(c.screen_point(Vector2(28,36)),c.screen_point(Vector2(395,200)))
    await settle()
    assert(art.editing and before==d.active_pixels())
    print("Box ",art.spec.width," ",art.spec.height)
    assert(abs(art.spec.width-367)<2)
    for i in 8:assert(art.grips[i][0].mouse_default_cursor_shape==[Control.CURSOR_FDIAGSIZE,Control.CURSOR_VSIZE,Control.CURSOR_BDIAGSIZE,Control.CURSOR_HSIZE][i%4])
    var corner=art.grips[4][0].get_global_rect().get_center()
    print("Corner ",corner," Panel ",art.panel.get_global_rect()," input ",art.input.get_global_rect())
    drag(corner,corner+Vector2(-55,-30))
    await settle()
    print("After resize ",art.spec.width," ",art.spec.height)
    assert(art.spec.height<160 and art.spec.width<360)
    art.controls["size"].value=40
    art.input.insert_text_at_caret("Hello world")
    art.controls.color.chip.color=Color("2382c5")
    art.controls.color.color_changed.emit()
    await settle()
    art._close(true)
    await settle()
    assert(d.layer_count()==2)
    var im=Image.create_from_data(480,260,false,Image.FORMAT_RGBA8,d.active_pixels())
    im.save_png("/tmp/first.png")
    var original=im.get_data()
    print("Text ",im.get_used_rect())
    assert(im.get_used_rect().size.x>80)
    d.select_layer(0)
    assert(before==d.active_pixels())
    d.select_layer(1)
    var r=im.get_used_rect()
    var original_source=d.layer_source()
    for ratio in [0.3,1.0]:
        main.layer_command(5)
        await settle()
        drag(c.screen_point(d.projected_point(Vector2(r.end))),c.screen_point(Vector2(r.position)+Vector2(r.size)*ratio))
        c.finish_interaction()
        await settle()
        assert(d.layer_source()==original_source and d.active_pixels()==original)
        assert(abs(d.timeline_info()[3][2]-ratio)<0.01)
        var rendered=Image.create_from_data(480,260,false,Image.FORMAT_RGBA8,d.flatten())
        assert(abs(rendered.get_used_rect().size.x-r.size.x*ratio)<3)
    assert(d.active_pixels()==original)
    main.layer_command(15)
    assert(d.layer_source().is_empty() and d.active_visible())
    c.undo()
    assert(d.layer_source().begins_with("T"))
    print("TEXT PASS")
    main.layer_command(14)
    await settle()
    assert(art.editing and art.input.text=="Hello world")
    art.controls.font.pressed.emit()
    await settle()
    var samples=art.panel.find_children("*","Button",true,false)
    var chosen=false
    for sample in samples:
        if sample.has_theme_font_override("font"):
            sample.pressed.emit()
            chosen=true
            break
    await settle()
    assert(chosen and not art.spec.font.is_empty())
    art._close(false)
    assert(d.active_pixels()==original)
    for kind in 4:
        for b in main.get_node("Tools").get_children():
            if b is MenuButton and b.text.begins_with("Rect"):b.get_popup().index_pressed.emit(kind)
        assert(art.tool==kind)
        var a=c.screen_point(Vector2(60,60))
        var b=c.screen_point(Vector2(200,190))
        if kind<2:drag(a,b)
        else:
            drag(a,a)
            drag(b,b)
            var end=c.screen_point(Vector2(65,200))
            drag(end,end)
            art._finish()
        await settle()
        assert(art.editing and c.transforming_shape() and art.spec.kind==kind)
        assert(art.panel.get_global_rect().position.x>=main.get_node("%Sidebar").global_position.x)
        art.controls.width0.value=12
        if kind==2:art.controls.width1.value=1
        else:art.controls.filled.button_pressed=true
        art._close(true)
        await settle()
        var bytes=d.active_pixels()
        assert(bytes!=before and d.layer_source().begins_with("S"))
        var shape=Image.create_from_data(480,260,false,Image.FORMAT_RGBA8,bytes)
        shape.save_png("/tmp/art%d.png"%kind)
        assert(shape.get_used_rect().size.x>135)
        main.layer_command(14)
        await settle()
        assert(not art.editing)
        main.layer_command(5)
        await settle()
        assert(art.editing and art.spec.widths[0]==12)
        art.controls.width0.value=4
        await settle()
        assert(d.active_pixels()!=bytes)
        art._close(false)
        assert(d.active_pixels()==bytes)
        await settle()
    main.save_project("/tmp/restored-art.gdpaint")
    await settle()
    main.close_project()
    await settle()
    main.open_project("/tmp/restored-art.gdpaint")
    await settle()
    d=c.document
    assert(d.layer_count()==6)
    d.select_layer(0)
    assert(d.active_pixels()==before)
    for i in range(1,6):
        d.select_layer(i)
        d.preview_filters(0,PackedFloat32Array([8,0,75,0,0,0]),PackedColorArray())
        d.commit_action()
        var effects=d.filter_settings()[1]
        assert(not effects.is_empty())
        main.layer_command(14 if i==1 else 5)
        await settle()
        assert(art.editing)
        for label in art.panel.find_children("*","Label",true,false):
            assert(label.text!="Effect")
        art._close(true)
        await settle()
        assert(d.filter_settings()[1]==effects)
    var saved=d.active_pixels()
    d.image_operation(4,Vector2i(260,480),Vector2i.ZERO)
    assert(art.source_transform(JSON.parse_string(d.layer_source().substr(1)))*Vector2(1,2)==Vector2(258,1))
    c.undo()
    assert(d.active_pixels()==saved)
    main.layer_command(15)
    assert(d.active_visible() and d.layer_source()=="")
    c.undo()
    assert(d.layer_source().begins_with("S"))
    print("ARTWORK PASS")
    quit()
