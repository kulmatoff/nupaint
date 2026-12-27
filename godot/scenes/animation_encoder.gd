extends Node

# Each export owns its subprocess and scratch files.
const SCALES=["lanczos","neighbor","bicubic","bilinear","area"]
var doc
var ext
var status
var stopped=false
var pid=-1
var folder=""
var owned=[]

func run(document,format_name,values,label,path):
    doc=document
    ext=format_name
    status=label
    var base=path.get_base_dir()
    var temp=base.path_join(".nupaint-%d-%d"%[OS.get_process_id(),Time.get_ticks_usec()])
    if DirAccess.make_dir_absolute(temp)!=OK:return "Cannot create temporary files in this folder."
    folder=temp
    return await _encode(path,values)

func _file(name):
    var path=folder.path_join(name)
    owned.append(path)
    return path

func _cleanup():
    for path in owned:
        if FileAccess.file_exists(path):DirAccess.remove_absolute(path)
    owned.clear()
    if folder:DirAccess.remove_absolute(folder)
    folder=""

func _exit_tree():
    if pid>0:OS.kill(pid)
    _cleanup()

func _run(args):
    pid=OS.create_process("ffmpeg",PackedStringArray(["-nostdin","-v","error","-y"]+args))
    if pid<=0:return false
    while OS.is_process_running(pid):
        if stopped:
            OS.kill(pid)
            pid=-1
            return false
        await get_tree().process_frame
    var result=OS.get_process_exit_code(pid)
    pid=-1
    return result==0

static func sequence(first,last,order):
    var frames=range(first-1,last)
    if order==1:frames.reverse()
    if order==2 and frames.size()>2:
        var back=frames.slice(1,-1)
        back.reverse()
        frames.append_array(back)
    return frames

func _encode(path,v):
    var snapshot=doc.timeline_snapshot()
    var frames=sequence(v.first,v.last,v.order)
    var size=Vector2i(snapshot.document_width(),snapshot.document_height())
    for i in frames.size():
        if stopped:return "Canceled"
        status.text="Rendering frame %d of %d"%[i+1,frames.size()]
        snapshot.timeline_seek(frames[i])
        var image=Image.create_from_data(size.x,size.y,false,Image.FORMAT_RGBA8,snapshot.flatten())
        if not v.get("transparent",false):
            var bg=Image.create_empty(size.x,size.y,false,Image.FORMAT_RGBA8)
            bg.fill(v.matte)
            bg.blend_rect(image,Rect2i(Vector2i.ZERO,size),Vector2i.ZERO)
            image=bg
        if image.save_png(_file("%04d.png"%i))!=OK:return "Cannot write frame. Check disk space."
        await get_tree().process_frame
    var output=_file("output."+ext)
    var input=["-filter_complex_threads","1","-filter_threads","1","-framerate",str(v.fps),"-i",folder.replace("%","%%").path_join("%04d.png")]
    var scale="scale=%d:%d:flags=%s"%[v.width,v.height,SCALES[v.scale]]
    var args=[]
    var failure="Encoding failed. Check that FFmpeg is on PATH and supports "+ext.to_upper()+"."
    if ext=="gif":
        var gen="palettegen=max_colors=%d:reserve_transparent=%d:stats_mode=%s"%[v.colors,int(v.transparent),["full","diff","single"][v.palette]]
        var use="paletteuse=dither=%d:bayer_scale=%d:alpha_threshold=%d:diff_mode=%d"%[v.dither,v.bayer,v.threshold,int(v.diff)]
        if v.palette==2:
            args=["-filter_complex","[0:v]"+scale+",split[a][b];[a]"+gen+"[p];[b][p]"+use+":new=1"]
        else:
            # Two passes avoid buffering the entire animation in the filter graph.
            status.text="Building palette…"
            var palette=_file("palette.png")
            if not await _run(input+["-vf",scale+","+gen,"-frames:v","1","-threads","1",palette]):return failure
            args=["-i",palette,"-filter_complex","[0:v]"+scale+"[a];[a][1:v]"+use]
        var flags=("+offsetting" if v.offset else "-offsetting")+("+transdiff" if v.delta else "-transdiff")
        args+=["-gifflags",flags,"-global_palette",str(int(v.global)),"-loop",str(v.loop),"-final_delay",str(v.delay)]
    else:
        args=["-vf",scale+",pad=ceil(iw/2)*2:ceil(ih/2)*2:color=0x"+v.matte.to_html(false),"-pix_fmt","yuv420p","-crf",str(v.crf)]
        if ext=="mp4":args+=["-c:v","libx264","-preset",["ultrafast","fast","medium","slow","veryslow"][v.preset],"-movflags","+faststart"]
        else:args+=["-c:v","libvpx-vp9","-b:v","0","-cpu-used",str(v.speed)]
    status.text="Encoding "+ext.to_upper()+"…"
    if not await _run(input+args+[output]) or stopped:return failure
    if DirAccess.rename_absolute(output,path)!=OK:return "Could not save the destination file."
    return ""
