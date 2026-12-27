extends SceneTree

func _initialize():run.call_deferred()
func run():
    var main=load("res://scenes/main.tscn").instantiate()
    root.add_child(main)
    for j in 4:await process_frame
    var c=main.get_node("%PaintCanvas")
    for size in [512,1024]:
        c.new_document(size,size,false)
        var d=c.document
        var im=Image.create_empty(size,size,false,Image.FORMAT_RGBA8)
        im.fill(Color.ORANGE)
        im.fill_rect(Rect2i(0,0,size/2,size/3),Color.RED)
        d.begin_action()
        d.set_layer_pixels(im.get_data())
        d.commit_action()
        for label in ["Cube","3D opaque","3D transparent"]:
            var mode=2 if label=="Cube" else 20
            if label=="3D transparent":
                im.fill(Color.TRANSPARENT)
                im.fill_rect(Rect2i(size*0.4,size*0.4,size*0.2,size*0.2),Color.YELLOW)
                d.begin_action()
                d.set_layer_pixels(im.get_data())
                d.commit_action()
                var params=PackedFloat32Array([511,0,100,150,60])
                d.stage_params(params)
            var durations=[]
            for i in 9:
                d.preview_filters(0,PackedFloat32Array([mode,0,-20,i*25,7,55]),PackedColorArray())
                var start=Time.get_ticks_usec()
                var data=d.flatten()
                durations.append((Time.get_ticks_usec()-start)*0.001)
                if size==512 or label=="3D transparent":print(label," ",i," ",hash(data))
            durations.sort()
            print("median ms ",label," ",size," ",durations[4])
        d.cancel_action()
    quit()
