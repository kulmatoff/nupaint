extends SceneTree
func _initialize():
    var d=PaintDocument.new()
    d.initialize_size(1024,1024,false)
    var im=Image.create_empty(1024,1024,false,Image.FORMAT_RGBA8)
    for label in ["sparse","solid"]:
        im.fill(Color.TRANSPARENT)
        im.fill_rect(Rect2i(217,355,590,314) if label=="sparse" else Rect2i(0,0,1024,1024),Color("ff7132"))
        im.fill_rect(Rect2i(305,418,210,114),Color("315d76aa"))
        d.set_layer_pixels(im.get_data())
        for id in [-1,18,19,2,20]:
            d.preview_shaders(false,5 if id==-1 else 0,0,0,Color.BLACK,true,63)
            d.preview_filters(0,PackedFloat32Array([id,0,-20,35,7,55] if id in [2,20] else [] if id==-1 else [id,0,28,647 if id==19 else 100,1,0]),PackedColorArray())
            var times=[]
            var result
            for i in 7:
                var start=Time.get_ticks_usec()
                result=d.flatten()
                times.append((Time.get_ticks_usec()-start)/1000.)
            times.sort()
            print(label," ",id," ",hash(result)," ",times[3]," ms")
    quit()
