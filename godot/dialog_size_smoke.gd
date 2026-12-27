extends SceneTree

func _initialize():
    run.call_deferred()

func settle():
    for i in 5:await process_frame

func check_bounds(dialog):
    assert(dialog.visible)
    assert(dialog.position.y>=0 and dialog.position.y+dialog.size.y<=root.size.y,
        "%s at %s with height %s exceeds %s"%[dialog.title,dialog.position,dialog.size.y,root.size])
    if dialog is AcceptDialog:
        var button=dialog.get_ok_button()
        assert(button.get_global_rect().end.y<=dialog.size.y)

func run():
    root.gui_embed_subwindows=true
    root.size=Vector2i(1280,800)
    var main=load("res://scenes/main.tscn").instantiate()
    root.add_child(main)
    await settle()
    var timeline=main.get_node("%Timeline")
    var host=main.get_node("ProjectBar/ToolsMenu")
    var mods=main.get_node("ModHost")
    for dim in [Vector2i(1280,800),Vector2i(800,480),Vector2i(640,480),Vector2i(1024,600)]:
        root.size=dim
        await settle()
        for i in [2,3,4]:
            timeline.export_as(i)
            var d=timeline.get_child(-1)
            check_bounds(d)
            await settle()
            check_bounds(d)
            assert(d.scroll.is_ancestor_of(d.restore))
            assert(d.restore.get_global_rect().end.y<=d.controls.first.get_global_rect().position.y)
            assert(d.restore.get_rect().end.x==d.restore.get_parent().size.x)
            print(d.title," at ",dim," -> ",d.size)
            if i==2:
                assert(not d.advanced.button_pressed and not d.controls.delay.is_visible_in_tree())
                assert(d.controls.colors is DragField)
                d.advanced.button_pressed=true
                await settle()
                d.status.text="Long export error message. ".repeat(100)
                d.scroll.scroll_vertical=10000
                await settle()
                check_bounds(d)
                assert(d.controls.delay.get_global_rect().end.y<=d.scroll.get_global_rect().end.y+1)
            d.hide()
            d.queue_free()
            await settle()
        for i in 8:
            match i:
                0:main.file_menu_action(0)
                1:host.studio._image(1)
                2:host.studio.find_children("*","PaintApiImages",true,false)[0].open(false)
                3:host._credits(0)
                4:main.get_node("Generators").open("P")
                5:timeline._choose_export()
                6:main.layer_command(9)
                7:
                    mods._show_status("Long error message.\n".repeat(120))
            await settle()
            var found=false
            for dialog in main.find_children("*","Window",true,false):
                if dialog.visible:
                    found=true
                    check_bounds(dialog)
                    if i==7:assert(dialog.get_node("Report").text.contains("Long error"))
                    if i==4:dialog.canceled.emit()
                    dialog.hide()
            assert(found,"Missing dialog %d"%i)
            await settle()
    print("DIALOG BOUNDS PASS")
    quit()
