/* Bounded value snapshots, never retained pointers into live source storage. */
static void sk_debug_local_u64(const char *name,const char *type_name,uint64_t value) {
    char text[SK_DEBUG_VALUE_SIZE];
    snprintf(text,sizeof(text),"%llu",(unsigned long long)value);
    sk_debug_set_local(name,type_name,text);
}
static void sk_debug_local_list(const char *name,const char *type_name,size_t length) {
    char text[SK_DEBUG_VALUE_SIZE];
    snprintf(text,sizeof(text),"<length=%zu>",length);
    sk_debug_set_local(name,type_name,text);
}
static void sk_debug_local_unicode_text(const char *name,const char *type_name,SkUtf8View value) {
    char text[SK_DEBUG_VALUE_SIZE]; size_t at=0,i=0;
    while(i<value.info.bytes && at+8<sizeof(text)) {
        unsigned char byte=value.data[i];
        if(byte==0 || byte=='\n' || byte=='\r' || byte=='\t' || byte=='\\') {
            text[at++]='\\'; text[at++]=byte==0?'0':byte=='\n'?'n':byte=='\r'?'r':byte=='\t'?'t':'\\'; ++i;
        } else if(byte<32 || byte==127) {at+=(size_t)snprintf(text+at,sizeof(text)-at,"\\x%02x",byte);++i;}
        else {size_t width=byte<128?1:byte<224?2:byte<240?3:4;
            if(width>value.info.bytes-i || at+width+4>=sizeof(text)) break;
            memcpy(text+at,value.data+i,width); at+=width; i+=width;
        }
    }
    if(i<value.info.bytes) {memcpy(text+at,"...",3);at+=3;}
    text[at]=0; sk_debug_set_local(name,type_name,text);
}
static void sk_debug_local_path(const char *name,const char *type_name,SkUnicodePathArgument value) {
    char text[SK_DEBUG_VALUE_SIZE]; size_t at=0,i=0;
    while(i<value.bytes && at+8<sizeof(text)) {
        unsigned char byte=value.data[i++];
        if(byte>=32 && byte<127 && byte!='\\') text[at++]=(char)byte;
        else at+=(size_t)snprintf(text+at,sizeof(text)-at,"\\x%02x",byte);
    }
    if(i<value.bytes) {memcpy(text+at,"...",3);at+=3;}
    text[at]=0; sk_debug_set_local(name,type_name,text);
}
