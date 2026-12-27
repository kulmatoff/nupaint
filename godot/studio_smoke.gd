extends SceneTree

func _initialize(): run.call_deferred()

func settle():
    for i in 5:await process_frame

func run():
    root.size = Vector2i(1280,800)
    var main = load("res://scenes/main.tscn").instantiate()
    root.add_child(main)
    await settle()
    var canvas = main.get_node("%PaintCanvas")
    var host = main.get_node("ProjectBar/ToolsMenu")
    var ui = host.studio
    var d = canvas.document
    canvas.new_document(24,32,false)
    ui._image(1)
    await settle()
    var fields={}
    for field in host.find_children("*","DragField",true,false):
        fields[field.caption]=field
    var centered=fields.Width.get_parent().get_child(0)
    var dialog=centered.get_window()
    assert(centered.is_visible_in_tree() and centered.button_pressed)
    assert(fields.Width.is_visible_in_tree() and fields.Height.is_visible_in_tree())
    assert(not fields.Left.is_visible_in_tree())
    centered.button_pressed=false
    await settle()
    for label in ["Left","Right","Top","Bottom"]:
        assert(fields[label].is_visible_in_tree())
    assert(not fields.Width.is_visible_in_tree() and centered.is_visible_in_tree())
    fields.Left.value=3
    fields.Bottom.value=4
    centered.button_pressed=true
    await settle()
    assert(fields.Width.is_visible_in_tree() and not fields.Left.is_visible_in_tree())
    centered.button_pressed=false
    await settle()
    dialog.confirmed.emit()
    dialog.hide()
    await settle()
    assert(d.document_width()==27 and d.document_height()==36)
    canvas.undo()
    assert(d.document_width()==24 and d.document_height()==32)
    print("CANVAS SIZE PASS")
    var image = Image.create_empty(24,32,false,Image.FORMAT_RGBA8)
    image.fill_rect(Rect2i(5,0,5,5),Color.RED)
    d.begin_action()
    d.set_layer_pixels(image.get_data())
    d.commit_action()
    d.make_checkpoint()
    ui._image(4)
    assert(d.document_width()==32 and d.document_height()==24)
    assert(d.flatten()[(5*32+31)*4]==255)
    ui._checkpoint(1)
    await settle()
    var compare=host.find_child("CheckpointCompare",true,false)
    var window=compare.get_window()
    print("Comparison size ",window.size,compare.size)
    assert(not window.unresizable and compare.size.x>400)
    assert(compare.before.get_size()==Vector2(24,32) and compare.after.get_size()==Vector2(32,24))
    var rect=compare.image_rect()
    var press=InputEventMouseButton.new()
    press.button_index=MOUSE_BUTTON_LEFT
    press.position=compare.position+rect.get_center()
    press.pressed=true
    window.push_input(press,true)
    var move=InputEventMouseMotion.new()
    move.position=press.position+Vector2(rect.size.x*0.25,0)
    move.button_mask=MOUSE_BUTTON_MASK_LEFT
    window.push_input(move,true)
    press.position=move.position
    press.pressed=false
    window.push_input(press,true)
    assert(is_equal_approx(compare.split,0.75))
    window.size=Vector2i(400,320)
    await settle()
    assert(compare.image_rect().size.x<rect.size.x and is_equal_approx(compare.split,0.75))
    window.hide()
    await settle()
    print("CHECKPOINT COMPARISON PASS")
    canvas.undo()
    assert(d.active_pixels()==image.get_data())
    canvas.redo()
    d.revert_checkpoint()
    ui.refresh()
    assert(d.active_pixels()==image.get_data())
    d.image_operation(1,Vector2i(27,38),Vector2i(1,2))
    assert(d.flatten()[(2*27+6)*4]==255)
    canvas.undo()
    d.add_layer()
    image.fill(Color.TRANSPARENT)
    image.fill_rect(Rect2i(0,28,24,3),Color.BLUE)
    d.begin_action()
    d.set_layer_pixels(image.get_data())
    d.commit_action()
    d.mask_below()
    assert(d.flatten()[28*24*4+3]==0)
    d.set_mask(PackedByteArray())
    d.add_layer()
    d.choose_many(0,1)
    main.layer_command(3)
    assert(d.layer_count()==2)
    canvas.undo()
    assert(d.layer_count()==3)
    d.delete_layer()
    d.revert_checkpoint()
    d.add_layer()
    d.begin_action()
    d.set_layer_pixels(image.get_data())
    d.commit_action()
    ui.refresh()
    await settle()
    var file=main.get_node("%FileMenu").get_popup()
    assert(file.get_item_id(file.item_count-1)==6)
    var fx = main.get_node("%Shaders")
    main.layer_command(9)
    await settle()
    var toggles={}
    for button in fx.find_children("*","CheckBox",true,false):toggles[button.text]=button
    for label in fx.find_children("*","Label",true,false):assert(label.text!="Order")
    for effect in ["Blur","Glow","3D","Cel / Toon • Depth","Transform"]:
        toggles[effect].button_pressed=true
        assert(d.flatten().size()==24*32*4)
        toggles[effect].button_pressed=false
    toggles.Pixelize.button_pressed=true
    toggles.Transform.button_pressed=true
    for label in fx.find_children("*","Label",true,false):
        if label.text=="Pixel size":label.get_parent().get_child(1).value=1
        if label.text=="Position X":label.get_parent().get_child(1).value=12
    var pages=fx.find_children("*","TabBar",true,false)[0]
    pages.current_tab=2
    await settle()
    var slots=fx.find_child("ShaderOrder",true,false)
    assert("Pixelize" in slots.get_child(0).text and "Transform" in slots.get_child(1).text)
    var from=slots.get_child(1).get_global_rect().get_center()
    var to=slots.get_child(0).get_global_rect().get_center()
    var down=InputEventMouseButton.new()
    down.position=from
    down.button_index=1
    down.pressed=true
    fx.push_input(down,true)
    var motion=InputEventMouseMotion.new()
    motion.position=to
    motion.button_mask=1
    motion.relative=to-from
    fx.push_input(motion,true)
    var up=InputEventMouseButton.new()
    up.position=to
    up.button_index=1
    fx.push_input(up,true)
    await settle()
    assert("Transform" in slots.get_child(0).text)
    fx.hide()
    await settle()
    var before=d.flatten()
    d.toggle_fx(1)
    assert(before!=d.flatten())
    d.toggle_fx(1)
    main.save_project("/tmp/studio-test.gdpaint")
    await settle()
    main.close_project()
    await settle()
    main.open_project("/tmp/studio-test.gdpaint")
    await settle()
    d=canvas.document
    assert(d.flatten()==before)
    assert(d.open_sections()!=0)
    main.layer_command(9)
    await settle()
    assert(pages.current_tab==2 and "Transform" in slots.get_child(0).text)
    fx.hide()
    await settle()
    ui.artwork.start(4)
    var click_at=canvas.screen_point(Vector2(8,9))
    drag(click_at,click_at,false)
    assert(ui.artwork.editing)
    await settle()
    assert(ui.artwork.fonts.size()>0)
    assert(ui.artwork.input.has_focus())
    assert(ui.artwork.input.global_position.distance_to(canvas.screen_point(Vector2(8,9)))<2)
    assert(ui.artwork.panel.get_parent()==main.get_node("%Sidebar/Column"))
    assert(ui.artwork.controls.color.get_node("Chip") is ColorRect)
    ui.artwork.input.insert_text_at_caret("Hello")
    await settle()
    assert(ui.artwork.spec.text=="Hello")
    ui.artwork._close(false)
    for child in host.get_children():
        if child is AcceptDialog:child.hide()
    await settle()
    ui.artwork.start(2)
    drag(canvas.screen_point(Vector2(1,1)),canvas.screen_point(Vector2(1,1)),false)
    drag(canvas.screen_point(Vector2(4,5)),canvas.screen_point(Vector2(4,5)),false)
    ui.artwork._finish()
    await settle()
    assert(ui.artwork.panel.get_parent()==main.get_node("%Sidebar/Column"))
    ui.artwork.controls.width0.value=12
    assert(ui.artwork.spec.widths[0]==12)
    ui.artwork._close(false)
    await settle()
    for child in host.get_children():
        if child is AcceptDialog:child.hide()
    await settle()
    d.import_static_image(image.get_data())
    await extra_checks(main,ui,host,canvas,d)
    print("STUDIO PASS")
    quit()

func drag(a,b,ctrl):
    var press = InputEventMouseButton.new()
    press.pressed=true
    press.button_index=1
    press.position=a
    press.ctrl_pressed=ctrl
    root.push_input(press,true)
    var move=InputEventMouseMotion.new()
    move.position=b
    move.relative=b-a
    move.button_mask=1
    move.ctrl_pressed=ctrl
    root.push_input(move,true)
    var up=InputEventMouseButton.new()
    up.button_index=1
    up.position=b
    root.push_input(up,true)

func extra_checks(main,ui,host,canvas,d):
    canvas.new_document(100,100,false)
    var im=Image.create_empty(100,100,false,Image.FORMAT_RGBA8)
    im.fill_rect(Rect2i(20,20,40,40),Color.WHITE)
    d.begin_action()
    d.set_layer_pixels(im.get_data())
    d.commit_action()
    canvas.reload_document()
    await settle()
    main.select_tool(6)
    canvas.mask_painting(true)
    var p=canvas.screen_point(Vector2(40,40))
    drag(p,p,false)
    assert(d.active_pixels()==im.get_data() and d.flatten()!=im.get_data())
    canvas.mask_painting(false)
    canvas.undo()
    assert(d.flatten()==im.get_data())
    for action in [ui._image.bind(0),ui._image.bind(1),ui._grid.bind(0)]:
        action.call()
        await settle()
        for child in host.get_children():
            if child is AcceptDialog:child.hide()
        await settle()
    d.render_art(true,"Test text","T{}",im.get_data(),1)
    assert(d.layer_kind(d.selected_layer())=="T")
    ui._image(4)
    var source=JSON.parse_string(d.layer_source().substr(1))
    assert(ui.artwork.source_transform(source)*Vector2(1,2)==Vector2(98,1))
    canvas.undo()
    assert(d.layer_source()=="T{}")
    canvas.undo()
    var api=ui.find_children("*","PaintApiImages",true,false)[0]
    api.open(false)
    api._received(0,200,[],im.save_png_to_buffer())
    assert(api.picture.texture.get_width()==100)
    api.popup.hide()
    await settle()
    print("MASK AND OFFLINE API PASS")
