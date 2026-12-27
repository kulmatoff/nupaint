extends SceneTree

func _initialize():run.call_deferred()

func drawing(d,frame,x,color):
    d.timeline_seek(frame)
    d.timeline_edit("blank",0,[])
    if x<0:return
    var image=Image.create_empty(32,24,false,Image.FORMAT_RGBA8)
    image.fill_rect(Rect2i(x,4,6,10),color)
    d.begin_action()
    d.set_layer_pixels(image.get_data())
    d.commit_action()

func frames(d):
    var result=[]
    var time=d.timeline_time()
    for frame in time.y:
        d.timeline_seek(frame)
        result.append(d.flatten())
    d.timeline_seek(time.x)
    return result

func run():
    for mode in ["down","selected","flatten","motion","shortened","shader"]:
        var d=PaintDocument.new()
        d.initialize_size(32,24,false)
        d.timeline_edit("length",8,[])
        drawing(d,0,1,Color.RED)
        drawing(d,3,10,Color.GREEN)
        drawing(d,6,-1,Color.BLACK)
        if mode=="selected":
            d.add_layer()
            drawing(d,4,24,Color.YELLOW)
        d.add_layer()
        drawing(d,0,18,Color.BLUE)
        drawing(d,2,-1,Color.BLACK)
        drawing(d,5,12,Color.CYAN)
        if mode=="shader":
            d.preview_filters(0,[16,0,75,0,0,0],[])
            d.commit_action()
        if mode=="motion":
            d.timeline_seek(0)
            d.timeline_edit("key",0,[])
            d.timeline_edit("opacity",0,[])
            d.timeline_seek(7)
            d.timeline_edit("pose",0,[6,0,1,1,0])
            d.set_layer_opacity(0.3)
            d.timeline_edit("opacity",0,[])
        if mode=="selected":d.choose_many(0,1)
        d.timeline_seek(1)
        var before=frames(d)
        var layers=d.layer_count()
        if mode=="shortened":d.timeline_edit("length",4,[])
        var time=d.timeline_time()
        if mode=="flatten":d.flatten_image()
        else:d.merge_down()
        assert(d.layer_count()==layers-1 and d.timeline_time()==time)
        if mode=="shortened":d.timeline_edit("length",8,[])
        assert(frames(d)==before,mode+" lost frames")
        var expected=PackedInt32Array(range(8) if mode in ["motion","shader"] else [0,2,3,5,6])
        assert(d.timeline_info()[0]==expected,mode+" lost drawing keys")
        if mode=="shortened":d.undo()
        assert(d.undo() and d.layer_count()==layers)
        assert(d.redo() and d.layer_count()==layers-1)
        if mode=="shortened":d.redo()
        assert(frames(d)==before)
        print("MERGE PASS ",mode)
    var main=load("res://scenes/main.tscn").instantiate()
    root.add_child(main)
    for i in 6:await process_frame
    var c=main.get_node("%PaintCanvas")
    c.new_document(32,24,false)
    var doc=c.document
    doc.timeline_edit("length",8,[])
    drawing(doc,0,2,Color.BLUE)
    drawing(doc,5,12,Color.GREEN)
    doc.add_layer()
    drawing(doc,0,20,Color.RED)
    drawing(doc,2,-1,Color.RED)
    doc.timeline_seek(4)
    var expected_frames=frames(doc)
    main.layer_command(3)
    assert(doc.layer_count()==1 and frames(doc)==expected_frames)
    var path=OS.get_temp_dir().path_join("merge-test-%d.gdpaint"%OS.get_process_id())
    main.save_project(path)
    main.close_project()
    main.open_project(path)
    assert(doc.timeline_time().x==4 and frames(doc)==expected_frames)
    DirAccess.remove_absolute(path)
    print("MERGE PROJECT PASS")
    quit()
