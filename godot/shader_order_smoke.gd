extends SceneTree

func _initialize(): run.call_deferred()
func settle():
    for i in 5:await process_frame

func mouse(view,position,down):
    var e=InputEventMouseButton.new()
    e.position=position
    e.global_position=position
    e.button_index=1
    e.pressed=down
    view.push_input(e,true)

func run():
    root.size=Vector2i(1280,800)
    var main=load("res://scenes/main.tscn").instantiate()
    root.add_child(main)
    await settle()
    var c=main.get_node("%PaintCanvas")
    var fx=main.get_node("%Shaders")
    var art=main.get_node("ProjectBar/ToolsMenu").studio.artwork
    var grid=fx.find_child("ShaderOrder",true,false)
    var pages=fx.find_children("*","TabBar",true,false)[0]
    var all=fx.find_child("ApplyAll",true,false)
    assert(pages.get_tab_title(2)=="Order")
    for kind in [4,0]:
        c.new_document(192,128,false)
        var d=c.document
        await settle()
        assert(art._constrain(0,Vector2.ZERO,Vector2(-4,7))==Vector2(-7,7))
        assert(art._constrain(2,Vector2.ZERO,Vector2(10,1))==Vector2(10,0))
        art.start(kind)
        art.points=[Vector2(30,24),Vector2(164,104)]
        art._finish()
        await settle()
        if kind==4:art.input.insert_text_at_caret("Retro")
        else:art.spec.filled=true
        art.spec.color="f0532eff"
        art.controls.preset.select(1)
        art.controls.preset.item_selected.emit(1)
        await settle()
        var preview=d.preview_retro(art._pixels(),true,art.tag+JSON.stringify(art.spec,"",true,true))
        assert((art.preview.texture.get_image().get_data() if kind==4 else d.flatten())==preview)
        if kind==4:
            assert(art.spec.size==128 and art.spec.font.ends_with("SpaceGrotesk-SemiBold.ttf") and art.spec.color=="ffffffff")
        var shifted=art.spec.duplicate(true)
        shifted.affine=[1,0,0,1,-56,0]
        var edge=d.preview_retro(art._pixels(),true,art.tag+JSON.stringify(shifted,"",true,true))
        for y in 128:
            assert(edge.slice(y*768,y*768+544)==preview.slice(y*768+224,(y+1)*768))
        if kind==4:art.preview.texture.get_image().save_png("/tmp/retro%d.png"%kind)
        art._close(true)
        await settle()
        var before=d.flatten()

        assert(before==preview and before!=d.active_pixels())
        for hidden in [true,false]:
            for button in main.get_node("%Layers").find_children("*","Button",true,false):
                if button.text=="Fx":
                    button.pressed.emit()
                    break
            await settle()
            assert((d.flatten()!=before)==hidden)
        var settings=d.shader_settings(false)
        assert(settings[0]==5 and settings[1]==12 and settings[4] and settings[5]==63)
        var params=d.shader_params()
        assert(params[0]==200)
        var filters=d.filter_settings()[1]
        assert(filters==PackedFloat32Array([1,0,6,0,0,0,19,0,28,647,0,0,20,0,0,16,0,55,21,0,-25,50,76,40]))
        main.layer_command(9)
        await settle()
        fx.find_children("*","PaintColorSwatch",true,false)[0].color_changed.emit()
        pages.current_tab=2
        await settle()
        var names=["Outline","Cel / Toon","Glow","Pixelize","3D","Quantization"]
        for i in 6:
            assert(grid.get_child(i).is_visible_in_tree() and names[i] in grid.get_child(i).text)
        assert(not grid.get_child(6).visible)
        var lenses=fx.find_children("*","DragField",true,false).filter(func(field):return field.suffix==" mm")
        assert(lenses.size()==2)
        var lens=lenses[1]
        var initial=lens.value
        lens.value=40
        await settle()
        assert(d.flatten()!=before)
        lens.value=initial
        await settle()
        assert(d.flatten()==before)
        var a=grid.get_child(0).get_global_rect().get_center()
        var b=grid.get_child(4).get_global_rect().get_center()
        mouse(fx,a,true)
        var motion=InputEventMouseMotion.new()
        motion.button_mask=1
        motion.position=b
        motion.global_position=b
        motion.relative=b-a
        fx.push_input(motion,true)
        await settle()
        print("Drag ",a," → ",b," ",grid.get_child(4).text)
        assert("Outline" in grid.get_child(4).text)
        var moved=d.flatten()
        assert(moved!=before)
        mouse(fx,b,false)
        fx.hide()
        await settle()
        main.save_project("/tmp/shader-order.gdpaint")
        await settle()
        main.close_project()
        await settle()
        main.open_project("/tmp/shader-order.gdpaint")
        await settle()
        d=c.document
        assert(moved==d.flatten())
        main.layer_command(9)
        await settle()
        assert(pages.current_tab==2 and "Outline" in grid.get_child(4).text)
        if kind==4:
            all.pressed.emit()
            await settle()
            assert(d.layer_source().is_empty() and d.filter_settings()[1].is_empty())
            assert(d.flatten()==moved)
            c.undo()
            assert(d.flatten()==moved and not d.layer_source().is_empty())
        else:assert(all.disabled and d.layer_source().begins_with("S"))
        fx.hide()
        main.layer_command(14 if kind==4 else 5)
        await settle()
        art.controls.preset.select(1)
        art.controls.preset.item_selected.emit(1)
        await settle()
        assert(d.flatten()==before)
        art.controls.preset.select(0)
        art.controls.preset.item_selected.emit(0)
        await settle()
        assert(d.flatten()==moved)
        art._close(false)
        await settle()
        assert(d.flatten()==moved)
    c.new_document(64,64,false)
    var group_doc=c.document
    var pixels=Image.create_empty(64,64,false,Image.FORMAT_RGBA8)
    pixels.fill(Color.RED)
    group_doc.begin_action()
    group_doc.set_layer_pixels(pixels.get_data())
    group_doc.commit_action()
    group_doc.group_layers(false)
    var mask=PackedByteArray()
    mask.resize(4096)
    for i in 2048:mask[i]=255
    group_doc.set_mask(mask)
    main.layer_command(10)
    await settle()
    assert(all.disabled)
    for toggle in fx.find_children("*","CheckBox",true,false):
        if toggle.text in ["Outline","Invert"]:toggle.button_pressed=true
    pages.current_tab=2
    await settle()
    assert(not all.disabled and "Outline" in grid.get_child(0).text and "Invert" in grid.get_child(1).text)
    var composite=group_doc.flatten()
    assert(composite!=pixels.get_data())
    all.pressed.emit()
    await settle()
    assert(group_doc.layer_count()==1 and group_doc.flatten()==composite)
    c.undo()
    assert(group_doc.layer_count()==2 and group_doc.flatten()==composite)
    print("ORDER AND PRESET PASS")
    quit()
