extends SceneTree

var renders=0

func surface(_source,_transform):
    renders+=1
    var image=Image.create_empty(32,32,false,Image.FORMAT_RGBA8)
    image.fill_rect(Rect2i(8,8,16,16),Color.RED)
    return [Vector2i.ZERO,image.get_size(),image.get_data()]

func _initialize():
    var doc=PaintDocument.new()
    doc.initialize_size(32,32,false)
    doc.set_meta("art_surface",surface)
    doc.put_art(true,"Text","T{}",doc.active_pixels())
    doc.preview_filters(0,[20,0,0,0,0,55],[])
    doc.commit_action()
    var initial=doc.flatten()
    assert(renders==1 and initial.count(255)>0)
    doc.select_layer(0)
    doc.begin_action()
    for i in 6:
        doc.set_layer_region(Rect2i(i,0,1,1),PackedByteArray([0,255,0,255]))
        assert(doc.flatten_region(Rect2i(0,0,32,1))[i*4+1]==255)
    doc.commit_action()
    assert(renders==1)
    doc.undo()
    assert(doc.flatten()==initial)
    doc.select_layer(1)
    var mask=PackedByteArray()
    mask.resize(32*32)
    doc.set_mask(mask)
    assert(doc.flatten()!=initial and renders==2)
    doc.undo()
    assert(doc.flatten()==initial)
    doc.timeline_seek(1)
    doc.flatten()
    assert(renders==3)
    # Consecutive edits before commit must invalidate even without a new revision.
    doc.initialize_size(32,32,false)
    doc.preview_filters(0,[18,0,1,100,0,0],[])
    doc.commit_action()
    doc.begin_action()
    for i in 3:
        var before=doc.flatten()
        doc.set_layer_region(Rect2i(i,0,1,1),PackedByteArray([255,0,0,255]))
        assert(doc.flatten()!=before)
    doc.cancel_action()
    assert(doc.flatten().count(0)==32*32*4)
    print("RENDER CACHE PASS")
    quit()
