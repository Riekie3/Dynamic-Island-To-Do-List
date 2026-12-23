"""Every command and public method a view calls on the panel's view models has a command of the brain, and every
command of Rust's `Command` is used by some scenario."""
import pathlib
import re
import sys

rust = pathlib.Path(__file__).resolve().parent.parent
models = rust.parent / "src" / "TaskIsland.App" / "ViewModels"

# C# name -> command, or why there is none.
MAP = {
    "Add": "add", "Undo": "undo", "IgnoreTypedDate": "ignore_typed_date", "CyclePriority": "cycle_priority",
    "SetPriority": "set_priority", "SetQuickAddList": "quick_add_list", "SelectList": "select_list",
    "SelectChipAt": "select_chip", "SelectToday": "select_today", "SelectNextChip": "select_next_chip",
    "SetFilter": "set_filter", "StartSearch": "start_search", "EndSearch": "end_search", "MoveAsync": "move_task",
    "Step": "step_task", "ToggleSteps": "toggle_steps", "SetStepsExpanded": "set_steps_expanded",
    "StartFocus": "start_focus", "SaveAndStartFocus": "save_and_focus", "Edit": "begin_edit", "CancelEdit": "cancel_edit",
    "SaveEdit": "save_edit", "Delete": "delete", "SetEditPriority": "set_edit_priority", "ChooseList": "set_edit_list",
    "SetDate": "set_edit_date", "ClearDue": "clear_due", "SetEditRepeat": "set_edit_repeat", "AddStep": "add_step",
    "RemoveStep": "remove_step", "MoveStep": "move_step", "NewList": "card_new_list", "RenameList": "rename_list",
    "OpenDeleteList": "delete_list_card", "MoveListAsync": "move_list", "MoveListToAsync": "move_list_to",
    "SetListColorAsync": "set_list_color", "PickSwatch": "pick_swatch", "SaveListEditor": "save_list_editor",
    "ChooseTarget": "choose_target", "ChooseMove": "choose_move", "ChooseDelete": "choose_delete",
    "ConfirmDeleteList": "confirm_delete_list", "CancelOverlay": "cancel_overlay", "ConfirmYes": "confirm_yes",
    "ConfirmNo": "confirm_no", "ClearCompleted": "clear_completed", "OpenWeek": "open_week", "Earlier": "week_earlier",
    "Later": "week_later", "Close": "close_week", "DismissNotice": "dismiss_notice", "NoticeAction": "notice_action",
    "DismissReminderBar": "dismiss_reminder", "ReminderBarDone": "reminder_done",
    "ReminderBarSnooze": "reminder_snooze", "CancelTransientUi": "cancel_transient", "PanelOpened": "panel_opened",
    "GroupIds": "question group_ids", "CanMoveList": "question can_move_list",
}
# Called by the brain itself, or by the settings window (step R1.6).
NOT_A_VIEW_ACTION = {
    "DoneFromFocusAsync", "AnotherFocusAsync", "ShowFocusFinished", "ReminderDotBrush", "DoneFromReminderAsync",
    "SnoozeFromReminderAsync", "ShowReminderBar", "RequestUpdateDetails", "InitializeAsync", "RefreshAsync",
    "ListSettingsChangedAsync", "TaskCount", "ListName", "ShowList", "ReportUnexpectedError", "CancelUndo",
    "ClearAllCompletedAsync", "RefreshTimeSensitiveState", "PlayLeaveAsync", "SetCompletedSilently", "Update",
    "UpdateDue", "ApplyStepDone", "StartEdit", "EndEdit", "StepsToSave", "SetDoneSilently", "Frozen", "Parse",
}

names = set()
for path in models.glob("*.cs"):
    if path.name.startswith("Settings"):
        continue
    text = path.read_text(encoding="utf-8-sig")
    for name in re.findall(r"\[RelayCommand[^\]]*\]\s*(?:public |private )?(?:async )?[\w<>?]+ (\w+)\(", text):
        names.add(name.removesuffix("Async"))
    names.update(re.findall(r"^    public (?:static )?(?:async )?(?!class|sealed|partial|record|event)[\w<>?\[\], ]+? (\w+)\(", text, re.M))

lower = {k.removesuffix("Async"): v for k, v in MAP.items()} | MAP
skip = {n.removesuffix("Async") for n in NOT_A_VIEW_ACTION} | NOT_A_VIEW_ACTION
unmapped = sorted(n for n in names if n not in lower and n not in skip)

messages = (rust / "crates" / "ti-bridge" / "src" / "messages.rs").read_text(encoding="utf-8")
body = messages[messages.index("pub enum Command<'a> {"):]
body = body[:body.index("\n}\n")]
variants = re.findall(r"^    (\w+)", body, re.M)
scenarios = "".join(p.read_text(encoding="utf-8") for p in (rust / "crates" / "ti-bridge" / "examples").rglob("*.rs"))
unused = [v for v in variants if f"Command::{v}" not in scenarios]
brain = (rust / "brain" / "Brain.Commands.cs").read_text(encoding="utf-8")
snake = lambda v: re.sub(r"(?<!^)(?=[A-Z])", "_", v).lower()
unhandled = [v for v in variants if f'case "{snake(v)}"' not in brain and v != "TestWake"]

print(f"{len(names)} C# actions, {len(unmapped)} without a command: {', '.join(unmapped)}")
print(f"{len(variants)} commands, {len(unhandled)} the brain does not know: {', '.join(unhandled)}")
print(f"{len(unused)} commands no scenario uses: {', '.join(unused)}")
sys.exit(1 if unmapped or unhandled or unused else 0)
