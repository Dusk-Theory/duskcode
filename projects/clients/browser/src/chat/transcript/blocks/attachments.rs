//! Sent photos and files, scoped to one message and released with its row.
use crate::{
    api,
    chat::{inspector::sources::object_url, keys::masked},
};
use dusk_protocol::thread::display::Sent;
use leptos::{html, prelude::*};

pub(super) fn render(thread: Option<String>, message: &Sent<'_>) -> impl IntoView + use<> {
    let files = message
        .files
        .iter()
        .chain(message.sounds.iter().map(|(_, path)| path))
        .map(|name| {
            let name = masked(name.rsplit(['/', '\\']).next().unwrap_or(name));
            view! {<span class="sent-file">{name}</span>}
        })
        .collect_view();
    let photos=(!message.pictures.is_empty()).then(||{
        let names=message.pictures.iter().map(|n|masked(n)).collect::<Vec<_>>();
        let count=names.len();
        let urls=RwSignal::new(vec![None::<String>;count]);
        let current=RwSignal::new(0usize);
        let dialog=NodeRef::<html::Dialog>::new();
        if let Some(thread)=thread{
            for (i,name) in message.pictures.iter().enumerate(){
                let thread=thread.clone();
                let name=name.to_string();
                leptos::task::spawn_local(async move{
                    if let Ok(bytes)=api::source_picture(&thread,&name,None).await
                        && !urls.is_disposed() && let Some(url)=object_url(&bytes){
                        urls.update(|v|v[i]=Some(url));
                    }
                });
            }
        }
        on_cleanup(move||{
            urls.with_untracked(|v|for url in v.iter().flatten(){let _=web_sys::Url::revoke_object_url(url);});
        });
        let step=move|next:bool|{
            let index=current.get_untracked();
            if let Some(to)=urls.with_untracked(|v|(1..count).map(|i|(index+if next{i}else{count-i})%count).find(|i|v[*i].is_some())){current.set(to);}
        };
        let tiles=names.into_iter().enumerate().map(|(i,name)|{
            let src=Memo::new(move |_|urls.with(|v|v[i].clone()));
            view!{<button class="sent-photo" disabled=move||src.get().is_none() on:click=move|_|{
                current.set(i);if let Some(d)=dialog.get_untracked(){let _=d.show_modal();}
            }><img src=move||src.get() alt=name/></button>}
        }).collect_view();
        view!{
            <div class="sent-strip">{tiles}</div>
            <dialog class="sent-gallery" node_ref=dialog on:keydown=move |ev|match ev.key().as_str(){
                "ArrowLeft"=>step(false),"ArrowRight"=>step(true),_=>()
            }>
                <form method="dialog"><button aria-label="Close photo">"×"</button></form>
                <img src=move||urls.with(|v|v[current.get()].clone()) alt="Attached photo"/>
                {(count>1).then(||view!{<nav>
                    <button aria-label="Previous photo" on:click=move|_|step(false)>"‹"</button>
                    {move||format!("{} / {}",current.get()+1,count)}
                    <button aria-label="Next photo" on:click=move|_|step(true)>"›"</button>
                </nav>})}
            </dialog>
        }
    });
    let has_files = !message.files.is_empty() || !message.sounds.is_empty();
    view! {{photos}{has_files.then(||view!{<div class="sent-strip">{files}</div>})}}
}
