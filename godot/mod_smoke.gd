extends SceneTree
func _initialize():run.call_deferred()
func settle():
    for i in 5:await process_frame

func run():
    root.size=Vector2i(1280,800)
    var main=load("res://scenes/main.tscn").instantiate()
    root.add_child(main)
    await settle()
    var host=main.get_node("ModHost")
    var tips=main.find_child("BrushTips",true,false)
    var gen=main.get_node("Generators")
    var c=host.canvas
    var d=c.document
    var fx=main.get_node("%Shaders")
    host.roots=[host.roots[0]]
    host.config=ConfigFile.new()
    host.config.set_value("enabled","starter",true)
    host.reload_mods()
    assert(host.errors.is_empty(),str(host.errors))
    if host.safe:
        assert(host.active.is_empty() and tips.item_count==4)
        print("SAFE MODE PASS")
        quit()
        return
    assert(host.active.has("starter") and tips.item_count==7 and gen.pack_particles.size()==2)
    assert(not PaintDocument.validate_pack_item("shaders",'{"name":"bad","r":"load(x)"}'))
    assert(not PaintDocument.validate_pack_item("brushes",'{"mask":"()"}'))
    host.reload_mods()
    assert(tips.item_count==7 and gen.pack_particles.size()==2)
    var hashes=[]
    for i in range(4,7):
        c.new_document(160,120,false)
        tips.select(i)
        tips.item_selected.emit(i)
        c.brush_size=20
        drag(c.screen_point(Vector2(35,60)),c.screen_point(Vector2(125,60)))
        c.finish_interaction()
        var pixels=d.active_pixels()
        assert(pixels.count(0)<pixels.size() and not hash(pixels) in hashes)
        hashes.append(hash(pixels))
        c.undo()
        assert(d.active_pixels().count(0)==pixels.size())
    print("PACK BRUSHES PASS")
    c.new_document(96,96,false)
    var im=Image.create_empty(96,96,false,Image.FORMAT_RGBA8)
    im.fill(Color.RED)
    d.set_layer_pixels(im.get_data())
    c.reload_document()
    main.layer_command(9)
    await settle()
    var selector=fx.find_child("PackShader",true,false)
    assert(selector.item_count==3)
    selector.select(1)
    selector.item_selected.emit(1)
    await settle()
    var params=d.timeline_properties().filter(func(row):return row[0]>=224)
    assert(params.size()==4 and params[1][1]=="Heat ripple · Amplitude")
    selector.select(2)
    selector.item_selected.emit(2)
    await settle()
    assert(d.flatten().slice(0,4)==PackedByteArray([0,0,255,255]))
    assert(d.timeline_properties().filter(func(row):return row[0]>=224).size()==1)
    var amount=fx.find_child("Key224",true,false).get_parent().get_child(1)
    amount.value=50
    await settle()
    assert(d.flatten()[0]==128 and d.flatten()[2]==128)
    fx.find_child("Key224",true,false).pressed.emit()
    fx.hide()
    await settle()
    var base=d.flatten()
    d.timeline_seek(10)
    main.layer_command(9)
    await settle()
    amount.value=100
    await settle()
    fx.hide()
    await settle()
    d.timeline_seek(5)
    var halfway=d.flatten()
    assert(halfway[0]==64 and halfway[2]==191)
    d.timeline_seek(0)
    assert(d.flatten()==base)

    gen.open("P")
    gen._change(4,"preset")
    await settle()
    assert(gen.settings.motion.name=="Fireflies")
    gen.playing.button_pressed=false
    gen.scrub.value=0.75
    assert(gen.clock==0.75)
    assert(gen._pixels(gen.dims,0.1)!=gen._pixels(gen.dims,0.5))
    gen._apply()
    await settle()
    var first=d.flatten()
    assert(first!=base)
    d.timeline_seek(5)
    var fifth=d.flatten()
    assert(fifth!=first)
    var snapshot=d.timeline_snapshot()
    snapshot.timeline_seek(0)
    assert(snapshot.flatten()==first)
    var path="/tmp/nu-pack-test.nupaint"
    main.save_project(path)
    await settle()
    main.close_project()
    await settle()
    host.config.clear()
    host.reload_mods()
    assert(tips.item_count==4 and tips.selected==0 and gen.pack_particles.is_empty())
    main.open_project(path)
    await settle()
    d=c.document
    d.timeline_seek(5)
    assert(d.flatten()==fifth)
    main.layer_command(14)
    await settle()
    assert(gen.settings.motion.name=="Fireflies")
    gen._close()
    d.select_layer(0)
    main.layer_command(9)
    await settle()
    assert(selector.item_count==1 and selector.get_item_text(0)=="Channel swap")
    fx.hide()
    await settle()
    assert(d.flatten()==fifth)
    assert(d.timeline_channels()[0][2]==PackedInt32Array([0,10]))
    assert(d.apply_filter(false,25))
    assert(d.flatten()==fifth)
    d.timeline_seek(0)
    assert(d.flatten()==first)
    print("EMBEDDED PARTICLES AND SHADERS PASS")
    print("MOD PASS")
    quit()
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
