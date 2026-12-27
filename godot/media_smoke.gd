extends SceneTree

func _initialize():run.call_deferred()

func run():
    root.size=Vector2i(1280,800)
    var main=load("res://scenes/main.tscn").instantiate()
    root.add_child(main)
    for i in 6:await process_frame
    var canvas=main.get_node("%PaintCanvas")
    var t=main.get_node("%Timeline")
    var d=canvas.document
    var host=main.get_node("ProjectBar/ToolsMenu")
    assert(host.get_popup().get_item_index(71)>=0)
    assert(not t.visible)
    t._toggle()
    assert(t.fold.button_pressed and t.visible)
    canvas.new_document(32,32,false)
    var api=host.studio.find_children("*","PaintApiImages",true,false)[0]
    api.open(false)
    # Red 100 ms, blue 200 ms with a local palette.
    var data="47494638396108000800f00000ff000000000021f904000a0000002c0000000008000800000207848fa9cbed5d000021f90400140000002c0000000008000800800000ff0000000207848fa9cbed5d00003b".hex_decode()
    api._received(0,200,[],data)
    for i in 200:
        if api.picture.texture:break
        await process_frame
    assert(api.picture.texture)
    api._insert()
    api.popup.hide()
    print("IMPORTED ",d.timeline_time(),d.timeline_info()[0])
    assert(d.timeline_time()==Vector3i(0,6,20))
    var center=(16*32+16)*4
    assert(d.active_pixels()[center]==255)
    t.seek(2)
    assert(d.active_pixels()[center+2]==255)
    t._toggle()
    for i in [2,3,4,5,6]:
        t.export_as(2 if i>=5 else i)
        var dialog=t.get_child(-1)
        assert(dialog.visible)
        var path="/tmp/gdpaint-test."+dialog.ext
        if i==2:
            assert(dialog.export_job==null)
            assert(dialog.Encoder.sequence(1,6,1)==[5,4,3,2,1,0])
            assert(dialog.Encoder.sequence(1,6,2)==[0,1,2,3,4,5,4,3,2,1])
            dialog.controls.first.value=4
            dialog.controls.last.value=2
            assert(dialog.get_ok_button().disabled and dialog.export_job==null)
            dialog.controls.first.value=1
            dialog.controls.last.value=6
            dialog.controls.order.select(0)
            dialog.controls.order.item_selected.emit(0)
            assert(not dialog.get_ok_button().disabled)
            print("GIF RANGE PASS")
        if i==6:
            path="/tmp/gdpaint-test-ping.gif"
            dialog.controls.palette.select(1)
            dialog.controls.transparent.button_pressed=false
            dialog.controls.colors.value=2
            dialog.controls.width.value=64
            dialog.controls.loop.value=3
            dialog.controls.delay.value=35
            dialog.controls.order.select(2)
            dialog.controls.dither.select(0)
        if i==5:
            dialog.controls.palette.select(2)
            path="/tmp/gdpaint-test-local.gif"
        var ok=await dialog.render(path)
        if not ok:print(dialog.status.text)
        assert(ok)
        var output=[]
        assert(OS.execute("ffprobe",["-v","error","-count_frames","-show_entries","stream=width,height,nb_read_frames","-of","csv=p=0",path],output)==0)
        assert(output[0].strip_edges()==("64,64,10" if i==6 else "32,32,6"))
        print("EXPORTED ",path)
        await process_frame
    t._toggle()
    assert(d.timeline_time().x==2)
    t.seek(0)
    d.preview_shaders(false,2,0,0,Color.WHITE,false,50)
    d.commit_action()
    t._sync()
    assert(t.shader_id==8)
    t.shader_field.value=3
    t.seek(5)
    t.shader_field.value=9
    assert(d.timeline_channels().size()==1)
    var pixels=[]
    for i in 6:
        t.seek(i)
        pixels.append(d.flatten())
    assert(d.apply_shader(false,true))
    for i in 6:
        t.seek(i)
        assert(pixels[i]==d.flatten())
    assert(d.timeline_channels().is_empty() and d.timeline_info()[0].size()==6)
    canvas.undo()
    assert(d.timeline_channels().size()==1)
    assert(d.apply_all_shaders(false))
    for i in 6:
        t.seek(i)
        assert(pixels[i]==d.flatten())
    canvas.new_document(32,32,false)
    d.timeline_edit("length",4,[])
    var im=Image.create_empty(32,32,false,Image.FORMAT_RGBA8)
    im.fill(Color.GRAY)
    d.set_layer_pixels(im.get_data())
    d.preview_filters(0,[16,0,70,0,0,0],[])
    d.commit_action()
    pixels.clear()
    for i in 4:
        t.seek(i)
        pixels.append(d.flatten())
    assert(pixels[0]!=pixels[2])
    assert(d.apply_filter(false,16))
    for i in 4:
        t.seek(i)
        assert(pixels[i]==d.flatten())
    # Baking only the first shader keeps the second shader and its own keys live.
    d.preview_shaders(false,2,0,0,Color.WHITE,false,50)
    d.preview_filters(0,[8,0,50,0,0,0],[])
    d.commit_action()
    t.seek(0)
    t.edit("shader",8,[4])
    t.edit("shader",88,[10])
    t.seek(3)
    t.edit("shader",8,[8])
    t.edit("shader",88,[90])
    var before=d.flatten()
    assert(d.apply_shader(false,true))
    assert(d.timeline_channels().size()==1 and d.timeline_channels()[0][0]==88)
    assert(d.flatten()==before)
    canvas.new_document(32,32,false)
    assert(d.set_frame_group(-1,"Outro",40,47))
    var original=d.timeline_time()
    api.open(false)
    api._received(0,200,[],data)
    for i in 200:
        if api.picture.texture:break
        await process_frame
    assert(api.picture.texture)
    api._insert()
    api.popup.hide()
    assert(d.timeline_time()==original and d.frame_groups()==[["Outro",40,47]])
    assert(d.active_pixels()[center]==255)
    print("MEDIA PASS")
    quit()

