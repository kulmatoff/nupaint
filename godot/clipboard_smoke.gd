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
func settle():
    for i in 5:await process_frame
func run():
    root.size=Vector2i(1280,800)
    var main=load("res://scenes/main.tscn").instantiate()
    root.add_child(main)
    await settle()
    var c=main.get_node("%PaintCanvas")
    var doc=c.document
    var menu=main.get_node("%FileMenu").get_popup()
    var index=menu.get_item_index(7)
    assert(index>=0)
    menu.about_to_popup.emit()
    assert(menu.is_item_disabled(index))
    assert(menu.is_item_disabled(menu.get_item_index(8)))
    c.new_document(79,43,false)
    var image=Image.create_empty(79,43,false,Image.FORMAT_RGBA8)
    image.fill_rect(Rect2i(1,2,52,31),Color(1,0,0,0.5))
    image.set_pixel(78,42,Color.BLUE)
    doc.set_layer_pixels(image.get_data())
    c.reload_document()
    await settle()
    ctrl(KEY_C)
    c.new_document(20,12,false)
    await settle()
    menu.about_to_popup.emit()
    assert(not menu.is_item_disabled(index))
    assert(not menu.is_item_disabled(menu.get_item_index(8)))
    var layers=doc.layer_count()
    menu.id_pressed.emit(8)
    await settle()
    assert(doc.layer_count()==layers+1 and doc.document_width()==20 and doc.document_height()==12)
    assert(doc.active_pixels().count(0)<20*12*4)
    c.undo()
    await settle()
    assert(doc.layer_count()==layers)
    ctrl(KEY_V)
    await settle()
    assert(doc.layer_count()==layers+1)
    c.undo()
    await settle()
    menu.id_pressed.emit(7)
    await settle()
    assert(doc.document_width()==79 and doc.document_height()==43)
    assert(doc.active_pixels()==image.get_data())
    assert(main.get_node("%Projects").text.contains("Clipboard*"))
    main.switch_project(0)
    await settle()
    assert(doc.document_width()==20 and doc.document_height()==12)
    print("CLIPBOARD PROJECT PASS")
    quit()
