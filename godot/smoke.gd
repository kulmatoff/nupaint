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
func settle():
    for i in 5:await process_frame
func run():
    root.size=Vector2i(1280,800)
    var main=load("res://scenes/main.tscn").instantiate()
    root.add_child(main)
    await settle()
    var c=main.get_node("%PaintCanvas")
    var doc=c.document
    var list=main.get_node("%Layers")
    var pos=list.get_child(0).get_child(0).get_global_rect().get_center()
    mouse(pos,1,true)
    mouse(pos,1,false)
    await settle()
    var click=InputEventMouseButton.new()
    click.button_index=1
    click.position=pos
    click.double_click=true
    click.pressed=true
    root.push_input(click,true)
    mouse(pos,1,false)
    await settle()
    var editor=list.get_child(0).get_node("Rename")
    assert(editor.visible)
    editor.text="Revised"
    key(KEY_ENTER)
    assert(doc.layer_name(doc.selected_layer())=="Revised")
    print("rename ok")
    await settle()
    assert("*" in root.title)
    c.undo()
    await settle()
    assert("*" not in root.title)
    c.new_document(200,200,false)
    var center=c.size/2+Vector2(-130,0)
    var s=c.screen_point(Vector2.RIGHT).distance_to(c.screen_point(Vector2.ZERO))
    var rect=Rect2i(80,80,40,40)
    var pixels=PackedByteArray()
    pixels.resize(40*40*4)
    pixels.fill(255)
    doc.set_layer_region(rect,pixels)
    c.reload_document()
    var initial=doc.active_pixels()
    ctrl(KEY_T)
    await settle()
    drag(center,center+Vector2(50,0)*s)
    key(KEY_ESCAPE)
    assert(initial==doc.active_pixels())
    ctrl(KEY_T)
    drag(center,center+Vector2(50,0)*s)
    key(KEY_ENTER)
    assert(alpha(doc,150,100)==255 and alpha(doc,100,100)==0)
    c.undo()
    assert(initial==doc.active_pixels())
    ctrl(KEY_T)
    drag(center+Vector2(20,20)*s,center+Vector2(40,40)*s)
    key(KEY_ENTER)
    assert(alpha(doc,135,135)==255)
    c.undo()
    ctrl(KEY_T)
    drag(center+Vector2(0,-34)*s,center+Vector2(24,-24)*s)
    key(KEY_ENTER)
    assert(alpha(doc,100,74)>0)
    c.undo()
    key(KEY_M,true)
    drag(center+Vector2(-20,-20)*s,center+Vector2(0,20)*s)
    ctrl(KEY_T)
    drag(center+Vector2(-10,0)*s,center+Vector2(-60,0)*s)
    key(KEY_ENTER)
    assert(alpha(doc,40,100)==255 and alpha(doc,110,100)==255 and alpha(doc,90,100)==0)
    print("TRANSFORM PASS")
    c.undo()
    ctrl(KEY_D)
    key(KEY_M,true)
    drag(center+Vector2(-20,-20)*s, center+Vector2(0,20)*s)
    ctrl(KEY_C)
    ctrl(KEY_V)
    assert(doc.layer_count()==2)
    var pasted=doc.active_pixels()
    assert(pasted[(100*200+90)*4+3]==255 and pasted[(100*200+110)*4+3]==0)
    doc.select_layer(0)
    assert(doc.active_pixels()==initial)
    c.undo()
    key(KEY_M,true)
    drag(center+Vector2(-20,-20)*s, center+Vector2(0,20)*s)
    ctrl(KEY_J,true)
    assert(doc.layer_count()==2 and doc.selected_layer()==1)
    var cut=doc.active_pixels()
    assert(cut[(100*200+90)*4+3]==255 and cut[(100*200+110)*4+3]==0)
    doc.select_layer(0)
    var source=doc.active_pixels()
    assert(source[(100*200+90)*4+3]==0 and source[(100*200+110)*4+3]==255)
    c.undo()
    assert(doc.layer_count()==1 and doc.active_pixels()==initial)
    ctrl(KEY_D)
    ctrl(KEY_J,true)
    assert(doc.layer_count()==1)
    print("CUT PASS")
    ctrl(KEY_D)
    for i in 40:
        main.select_tool(17+i%5)
        drag(center+Vector2(8,0)*s,center+Vector2(14,4)*s)
        if i%4==0:await process_frame
    await settle()
    print("WARP PASS")
    key(KEY_D)
    assert(c.tool==3)
    c.new_document(200,200,false)
    doc.set_layer_region(rect,pixels)
    main.add_layer()
    doc.set_layer_region(rect,pixels)
    doc.choose_many(0,1)
    ctrl(KEY_G)
    main.change_blend(3)
    main.choose_layer(2)
    key(KEY_M,true)
    drag(center-Vector2(10,10)*s,center+Vector2(10,10)*s)
    key(KEY_M)
    ctrl(KEY_T)
    await settle()
    drag(center,center+Vector2(50,0)*s)
    key(KEY_ENTER)
    for i in 2:
        doc.select_layer(i)
        var data=doc.active_pixels()
        assert(data[(100*200+50)*4+3]==255)
        assert(data[(100*200+100)*4+3]==0)
        assert(data[(100*200+115)*4+3]==255)
    c.undo()
    for i in 2:
        doc.select_layer(i)
        assert(doc.active_pixels()==initial)
    main.choose_layer(2)
    key(KEY_DELETE)
    assert(doc.layer_count()==1 and alpha(doc,100,100)==0)
    ctrl(KEY_A)
    ctrl(KEY_J)
    ctrl(KEY_J)
    assert(doc.layer_name(1)=="Selection" and doc.layer_name(2)=="Selection 2")
    main.fold_sidebar()
    await settle()
    var picker=main.get_node("%LabPicker")
    assert(!picker.get_node("WheelRow/ColorPlane").visible)
    for path in ["Selection/Preview","WheelRow/HarmonyColors","SavedColors","LRow/LSlider"]:
        assert(picker.get_node(path).is_visible_in_tree())
    print("GROUP AND MIRROR PASS")
    main.fold_sidebar()
    key(KEY_M)
    await settle()
    await check_shaders(main,c,doc)
    c.new_document(1024,768,false)
    # At 200%, the center between the toolbar and sidebar is 65 image pixels
    # left of the document center. It must stay put after mirroring.
    ctrl(KEY_2)
    doc.set_layer_region(Rect2i(427,364,40,40), pixels)
    key(KEY_M)
    ctrl(KEY_T)
    drag(center,center+Vector2(120,0))
    key(KEY_ENTER)
    assert(alpha(doc,387,384)==255 and alpha(doc,447,384)==0)
    print("ZOOM MIRROR PASS")
    await check_channels(main,c)
    await check_folders(main,c,doc,list)
    quit()

func check_folders(main,c,doc,list):
    c.new_document(4,1,false)
    doc.set_layer_pixels(PackedByteArray([0,0,255,255,0,0,255,128,0,0,0,0,0,0,0,0]))
    ctrl(KEY_N)
    assert(doc.layer_count()==2)
    var red=PackedByteArray([255,0,0,255,255,0,0,255,255,0,0,255,255,0,0,255])
    doc.set_layer_pixels(red)
    ctrl(KEY_G,false,true)
    assert(doc.active_pixels()==red)
    var clipped=PackedByteArray([255,0,0,255,255,0,0,128,0,0,0,0,0,0,0,0])
    assert(doc.flatten()==clipped)
    await settle()
    var e=InputEventMouseButton.new()
    e.position=list.get_child(1).get_global_rect().position+Vector2(30,-1)
    e.alt_pressed=true
    e.button_index=1
    e.pressed=true
    root.push_input(e,true)
    e.pressed=false
    root.push_input(e,true)
    assert(doc.flatten()==red)
    main.undo()
    assert(doc.flatten()==clipped)
    ctrl(KEY_N)
    doc.set_layer_pixels(PackedByteArray([0,255,0,255,0,255,0,255,0,255,0,255,0,255,0,255]))
    ctrl(KEY_G,false,true)
    assert(doc.flatten()==PackedByteArray([0,255,0,255,0,255,0,128,0,0,0,0,0,0,0,0]))
    main.layer_eye_clicked(0)
    assert(doc.flatten()[3]==0)
    main.undo()
    main.undo()
    main.undo()
    assert(doc.flatten()==clipped)
    doc.choose_many(0,1)
    ctrl(KEY_G)
    assert(doc.layer_count()==3 and doc.selected_layer()==2)
    doc.rename_layer("Ink")
    await settle()
    list.get_child(0).get_node("Fold").pressed.emit()
    assert(!list.get_child(1).visible)
    assert(doc.flatten()==clipped)
    doc.set_layer_opacity(0.5)
    assert(doc.flatten()[3]==128 and doc.flatten()[7]==64)
    main.undo()
    main.layer_eye_clicked(2)
    assert(doc.flatten()[3]==0 and doc.layer_visible(1))
    main.layer_eye_clicked(2)
    assert(doc.flatten()==clipped)
    list.get_child(0).get_node("Fold").pressed.emit()
    assert(list.get_child(1).visible)
    main.choose_layer(1)
    main.layer_eye_clicked(1)
    assert(doc.layer_visible(0) and doc.flatten()[2]==255)
    main.layer_eye_clicked(1)
    main.choose_layer(2)
    ctrl(KEY_G)
    assert(doc.layer_count()==4)
    ctrl(KEY_C)
    ctrl(KEY_V)
    assert(doc.layer_count()==8 and doc.selected_layer()==7)
    assert(list.get_child(0).get_node("LayerName").depth==0)
    main.undo()
    assert(doc.layer_count()==4)
    ctrl(KEY_G,true)
    assert(doc.layer_count()==3 and doc.layer_name(2)=="Ink")
    main.drop_layers(1,2,-1)
    assert(doc.selected_layer()==2 and list.get_child(0).get_node("LayerName").depth==0)
    main.drop_layers(2,1,0)
    assert(doc.selected_layer()==1 and list.get_child(1).get_node("LayerName").depth==1)
    ctrl(KEY_N,true)
    assert(main.get_node("%NewFile").visible)
    main.get_node("%NewFile").hide()
    main.get_node("%NewWidth").text="8"
    main.get_node("%NewHeight").text="3"
    main.create_new_file()
    ctrl(KEY_V)
    assert(doc.layer_count()>=5)
    assert(list.get_child(0).get_node("LayerName").folder)
    print("CLIPBOARD FOLDERS AND CLIPPING PASS")

func check_channels(main,c):
    var picker=main.get_node("%LabPicker")
    var menu=picker.get_node("%Mode").get_popup()
    var fields=picker.get_node("Channels")
    for mode in [2,3,4,5,1,0,3]:
        menu.id_pressed.emit(mode)
        assert(fields.visible==(mode>=2))
        if mode>=2:
            assert(fields.get_child(3).visible==(mode==3))
            fields.get_child(0).value=200
    picker.set_rgb_color(Color.WHITE)
    fields.get_child(0).value=100
    assert(picker.get_selected_color()==Color.CYAN)
    main.select_tool(13)
    var active_tint=main.get_node("%SelectMenu").modulate
    main.select_tool(0)
    assert(main.get_node("%Brush").modulate==active_tint and active_tint!=Color.WHITE)
    assert(not main.has_node("Tools/Glaze"))
    picker.get_node("Options/Eyedropper").button_down.emit()
    picker.get_node("Options/Eyedropper").button_up.emit()
    await settle()
    var dropper=picker.get_node("Options/Eyedropper")
    assert(dropper.get_child(-1).visible and c.tool==0)
    dropper.get_child(-1).hide()
    await settle()
    main.select_tool(13)
    mouse(Vector2(510,400),1,true)
    mouse(Vector2(510,400),1,false)
    await process_frame
    var match_color=c.get_node("MatchColor")
    match_color.pressed.emit()
    await process_frame
    assert(match_color.find_children("*","LabPicker",true,false)[0] is LabPicker and match_color.get_node("Popup").visible)
    match_color.find_children("*","LabPicker",true,false)[0].set_rgb_color(Color.BLUE)
    match_color.find_children("*","LabPicker",true,false)[0].get_node("%Alpha").value=80
    await process_frame
    assert(match_color.chip.color==Color(0,0,1,0.8))
    match_color.get_node("Popup").hide()
    c.finish_interaction()
    print("COLOR MODES AND SELECTOR PASS")


func check_shaders(main,c,doc):
    var fx=main.get_node("%Shaders")
    c.new_document(300,150,false)
   
    var data=PackedByteArray()
    data.resize(40*40*4)
    data.fill(255)
    doc.set_layer_region(Rect2i(110,50,40,40),data)
    var before=doc.active_pixels()
    main.layer_command(9)
    await process_frame
    var controls={}
    for toggle in fx.find_children("*","CheckBox",true,false):
        controls[toggle.text.to_lower()]=toggle
    for pair in [["block",8],["threshold",9],["thickness",16],["placement",18]]:
        controls[pair[0]]=fx.find_child("Key"+str(pair[1]),true,false).get_parent().get_child(1)
    controls.apply_pixelize=controls.pixelize.get_parent().get_child(2)
    controls.apply_outline=controls.outline.get_parent().get_child(2)
    controls.color_button=fx.find_children("*","PaintColorSwatch",true,false)[0]
    assert(fx.visible and controls.apply_pixelize.disabled and controls.apply_outline.disabled)
    assert(controls.sharp.button_pressed and controls.threshold.value==1)
    controls.outline.button_pressed=true
    controls.thickness.value=4
    assert(controls.block is DragField and controls.thickness is DragField and controls.threshold is DragField)
    controls.color_button.pressed.emit()
    await process_frame
    assert(controls.color_button.get_node("Popup").visible and controls.color_button.find_children("*","LabPicker",true,false)[0] is LabPicker)
    controls.color_button.find_children("*","LabPicker",true,false)[0].set_rgb_color(Color.RED)
    await process_frame
    controls.color_button.get_node("Popup").hide()
    assert(doc.active_pixels()==before)
    assert(doc.flatten_region(Rect2i(106,60,1,1))==PackedByteArray([255,0,0,255]))
    controls.placement.select(1)
    fx._preview()
    assert(doc.flatten_region(Rect2i(110,60,1,1))==PackedByteArray([255,0,0,255]))
    assert(doc.flatten_region(Rect2i(109,60,1,1))[3]==0)
    var outline_only=doc.flatten()
    assert(controls.apply_pixelize.disabled and not controls.apply_outline.disabled)
    controls.pixelize.button_pressed=true
    controls.block.value=9
    await settle()
    var preview=doc.flatten()
    fx.hide()
    await settle()
    assert(doc.active_pixels()==before)
    main.layer_command(9)
    await process_frame
    assert(controls.pixelize.button_pressed and controls.outline.button_pressed)
    controls.block.value=15
    controls.sharp.button_pressed=true
    controls.threshold.value=71
    fx.close_requested.emit()
    await process_frame
    assert(not fx.visible)
    var settings=doc.shader_settings(false)
    assert(settings[0]==15 and settings[4] and settings[5]==71)
    main.undo()
    assert(doc.flatten()==preview)
    main.layer_command(9)
    await process_frame
    controls.sharp.button_pressed=true
    controls.threshold.value=75
    await settle()
    var sharp_preview=doc.flatten()
    assert(sharp_preview!=preview)
    controls.apply_pixelize.pressed.emit()
    await settle()
    assert(doc.flatten()==sharp_preview and doc.active_pixels()!=before)
    assert(doc.shader_settings(false)[0]==0 and doc.shader_settings(false)[1]==4)
    main.undo()
    main.layer_command(9)
    await process_frame
    controls.apply_outline.pressed.emit()
    await settle()
    assert(doc.active_pixels()==outline_only)
    assert(doc.shader_settings(false)[0]==9 and doc.shader_settings(false)[1]==0)
    main.undo()
    assert(doc.active_pixels()==before and doc.flatten()==sharp_preview)
    main.undo()
    assert(doc.active_pixels()==before and doc.flatten()==preview)
    main.undo()
    main.add_layer()
    doc.set_layer_region(Rect2i(150,50,40,40),data)
    doc.choose_many(0,1)
    main.layer_command(7)
    main.layer_command(10)
    await process_frame
    controls.outline.button_pressed=true
    controls.placement.select(1)
    fx._preview()
    assert(doc.flatten_region(Rect2i(150,65,1,1))[0]==255)
    assert(doc.flatten_region(Rect2i(189,65,1,1))[0]==0)
    var group_preview=doc.flatten()
    controls.pixelize.button_pressed=true
    controls.apply_outline.pressed.emit()
    await settle()
    assert(doc.shader_settings(false)[0]==8)
    assert(doc.layer_count()==1 and doc.active_pixels()==group_preview)
    main.undo()
    assert(doc.layer_count()==3)
    print("SHADERS PASS")

func key(code,shift=false):
    for down in [true,false]:
        var e=InputEventKey.new()
        e.keycode=code
        e.shift_pressed=shift
        e.pressed=down
        root.push_input(e,true)
func drag(a,b):
    mouse(a,1,true)
    var m=InputEventMouseMotion.new()
    m.button_mask=1
    m.position=b
    m.relative=b-a
    root.push_input(m,true)
    mouse(b,1,false)
func alpha(doc,x,y):
    return doc.flatten_region(Rect2i(x,y,1,1))[3]
