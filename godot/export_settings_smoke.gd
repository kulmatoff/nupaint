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
    var t=main.get_node("%Timeline")
    for key in ["SaveProject","OpenProject","ImportImage","SaveDialog"]:
        assert(main.get_node("%"+key).use_native_dialog)
    c.new_document(32,32,false)
    var img=Image.create_empty(32,32,false,Image.FORMAT_RGBA8)
    for x in 32:
        img.fill_rect(Rect2i(x,0,1,32),Color.from_hsv(x/32.,1.,1.))
    c.document.set_layer_pixels(img.get_data())
    c.reload_document()
    t.export_as(2)
    var d=t.get_child(-1)
    assert(d.controls.colors is DragField)
    d.controls.last.value=1
    d.controls.transparent.button_pressed=false
    d.controls.colors.value=3
    d.controls.loop.value=7
    d.controls.matte.color=Color.PURPLE
    d.controls.fps.value=13
    var base=OS.get_temp_dir().path_join("gdpaint-export-test-%d"%OS.get_process_id())
    assert(await d.render(base+".gif"))
    assert(FileAccess.get_file_as_bytes(base+".gif").slice(0,3).get_string_from_ascii()=="GIF")
    await settle()
    var prefs=c.document.export_settings
    assert(not prefs.is_empty())
    main.save_project(base+".gdpaint")
    await settle()
    main.close_project()
    await settle()
    assert(c.document.export_settings.is_empty())
    main.open_project(base+".gdpaint")
    await settle()
    assert(c.document.export_settings==prefs)
    t.export_as(2)
    d=t.get_child(-1)
    assert(d.controls.colors.value==3 and d.controls.loop.value==7)
    assert(d.controls.fps.value==13 and d.controls.last.value==1)
    assert(d.controls.matte.color.to_html()==Color.PURPLE.to_html())
    d.restore.pressed.emit()
    assert(d.visible and d.controls.colors.value==256 and d.controls.loop.value==0)
    assert(c.document.export_settings.is_empty())
    d.hide()
    d.queue_free()
    await settle()
    for suffix in [".gif",".gdpaint"]:DirAccess.remove_absolute(base+suffix)
    print("EXPORT SETTINGS PASS")
    quit()
